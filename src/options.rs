use std::path::PathBuf;

use clap::Parser;

use crate::filelist::{read_filelist, Comment};
use crate::loader::STDIN_PATH;
use crate::search::{find_algorithm, list_algorithms, SearchAlgorithm};

/// Appended to `--help`. The directory walk's skipping rules cannot be inferred
/// from the flag list, and leaving them undocumented was the defect in the
/// symlink issue — the skipping itself matches `grep -r` and is intended.
const DIRECTORY_WALK_HELP: &str = concat!(
    "Directory arguments are searched recursively.\n",
    "Dotfiles, dot-directories, and symlinks encountered during the walk are\n",
    "skipped (pass --hidden to search dotfiles and dot-directories); a symlink\n",
    "named directly on the command line is still followed.",
);

/// A clap flag struct: one boolean per independent flag, which is the shape
/// `clap`'s derive expects, so the lint's state-machine advice does not apply.
#[allow(clippy::struct_excessive_bools)]
#[derive(Parser, Debug)]
#[command(
    name = "greep",
    version,
    about = "A simple grep",
    after_help = DIRECTORY_WALK_HELP
)]
pub struct Args {
    #[arg(short, long)]
    pub verbose: bool,

    #[arg(short, long)]
    pub timing: bool,

    #[arg(short, long, default_value = "bf")]
    pub algorithm: String,

    #[arg(short, long)]
    pub list: bool,

    #[arg(short, long)]
    pub filelist: Option<PathBuf>,

    /// Also search hidden files and directories (names starting with a dot)
    #[arg(long)]
    pub hidden: bool,

    #[arg(value_name = "STRING", required_unless_present = "list")]
    pub search_word: Option<String>,

    #[arg(value_name = "FILES")]
    pub files: Vec<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("search string must not be empty")]
    EmptySearchWord,
    #[error("unknown algorithm '{0}'. Run 'greep -l' to see available algorithms.")]
    UnknownAlgorithm(String),
    #[error("cannot combine -f/--filelist with positional file arguments")]
    ConflictingFileArgs,
    #[error("unable to open filelist '{0}': {1}")]
    FilelistOpen(PathBuf, std::io::Error),
}

#[derive(Debug)]
pub struct ResolvedArgs {
    pub verbose: bool,
    pub timing: bool,
    pub algorithm_code: String,
    /// The algorithm `algorithm_code` names, looked up once here so that no
    /// worker can meet an unknown code.
    pub algorithm: &'static dyn SearchAlgorithm,
    pub search_word: String,
    /// The paths to search, as given. Directories are not yet expanded: the walk
    /// runs alongside the search, so that it is not a serial prelude to it.
    pub paths: Vec<PathBuf>,
    /// Whether the directory walk searches dotfiles and dot-directories
    /// (`--hidden`) instead of skipping them.
    pub hidden: bool,
    /// The manifest given with `-f`, if any, and the comment lines it skipped,
    /// for `-v` to report. One field, so comments cannot exist without a
    /// manifest to name.
    pub filelist: Option<(PathBuf, Vec<Comment>)>,
}

pub fn print_algorithm_list() {
    for (code, name) in list_algorithms() {
        println!("{code:<6} {name}");
    }
}

pub fn resolve(args: Args) -> Result<ResolvedArgs, AppError> {
    // Guard at the argument boundary, so no empty word reaches an algorithm;
    // their own empty-word guards stay only as a defense. `grep ""` matches every line; silently matching nothing was worse
    // than either answer.
    // clap enforces `required_unless_present = "list"`, and `--list` returns in
    // main before this runs, so `None` is unreachable in practice. Folding it
    // into the empty case degrades gracefully instead of asserting.
    let search_word = args.search_word.unwrap_or_default();
    if search_word.is_empty() {
        return Err(AppError::EmptySearchWord);
    }

    let Some(algorithm) = find_algorithm(&args.algorithm) else {
        return Err(AppError::UnknownAlgorithm(args.algorithm));
    };

    if args.filelist.is_some() && !args.files.is_empty() {
        return Err(AppError::ConflictingFileArgs);
    }

    let (paths, filelist) = if let Some(path) = args.filelist {
        let list = read_filelist(&path).map_err(|e| AppError::FilelistOpen(path.clone(), e))?;
        (list.paths, Some((path, list.comments)))
    } else if !args.files.is_empty() {
        // `-` means stdin only here. A manifest lists file names, so a `-` line
        // in one is a file.
        let paths = args.files.into_iter().map(|path| {
            if path.as_os_str() == "-" {
                PathBuf::from(STDIN_PATH)
            } else {
                path
            }
        });
        (paths.collect(), None)
    } else {
        (vec![PathBuf::from(STDIN_PATH)], None)
    };

    Ok(ResolvedArgs {
        verbose: args.verbose,
        timing: args.timing,
        algorithm_code: args.algorithm,
        algorithm,
        search_word,
        paths,
        hidden: args.hidden,
        filelist,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::Match;

    fn base_args() -> Args {
        Args {
            verbose: false,
            timing: false,
            algorithm: "bf".to_string(),
            list: false,
            filelist: None,
            hidden: false,
            search_word: Some("word".to_string()),
            files: vec![],
        }
    }

    /// #25: the flag is spelled `--hidden` on the command line, and reaches
    /// `ResolvedArgs` unchanged. No short flag is defined, so a stray `-H`
    /// stays a clap error rather than silently meaning something else.
    #[test]
    fn hidden_flag_is_parsed_and_carried_into_resolved_args() {
        let args = Args::try_parse_from(["greep", "--hidden", "word", "file"]).unwrap();
        assert!(args.hidden);
        assert!(resolve(args).unwrap().hidden);

        let default = Args::try_parse_from(["greep", "word", "file"]).unwrap();
        assert!(!default.hidden);
        assert!(!resolve(default).unwrap().hidden);

        let err = Args::try_parse_from(["greep", "-H", "word", "file"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::UnknownArgument);
    }

    #[test]
    fn empty_search_word_errors() {
        let mut args = base_args();
        args.search_word = Some(String::new());
        let err = resolve(args).unwrap_err();
        assert!(matches!(err, AppError::EmptySearchWord));
    }

    #[test]
    fn unknown_algorithm_errors() {
        let mut args = base_args();
        args.algorithm = "nope".to_string();
        let err = resolve(args).unwrap_err();
        assert!(matches!(err, AppError::UnknownAlgorithm(code) if code == "nope"));
    }

    #[test]
    fn resolves_every_listed_algorithm_to_one_that_searches() {
        for (code, _) in list_algorithms() {
            let mut args = base_args();
            args.algorithm = code.to_string();
            let resolved = resolve(args).unwrap();
            let matches = resolved.algorithm.search("word", b"no\na word here\n");
            assert_eq!(
                matches,
                vec![Match {
                    line_number: 2,
                    line: "a word here".to_string(),
                }],
                "algorithm {code}"
            );
        }
    }

    #[test]
    fn filelist_and_positional_files_conflict() {
        let mut args = base_args();
        args.filelist = Some(PathBuf::from("/tmp/somelist"));
        args.files = vec![PathBuf::from("a.txt")];
        let err = resolve(args).unwrap_err();
        assert!(matches!(err, AppError::ConflictingFileArgs));
    }

    #[test]
    fn defaults_to_stdin_when_no_files_given() {
        let args = base_args();
        let resolved = resolve(args).unwrap();
        assert_eq!(resolved.paths, vec![PathBuf::from("/dev/stdin")]);
    }

    #[test]
    fn uses_positional_files_when_given() {
        let mut args = base_args();
        args.files = vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")];
        let resolved = resolve(args).unwrap();
        assert_eq!(
            resolved.paths,
            vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")]
        );
    }
}
