# greep

> _A small, threaded, literal-string grep — built to compare search algorithms, not to replace grep._

`greep` searches files for a **literal string** and prints the lines that contain it. It searches files in parallel on a fixed pool of threads, reads small files into memory and memory-maps large ones, and lets you swap the underlying substring-search algorithm with a flag. Its distinguishing feature is the built-in timing instrumentation: `-a` picks the algorithm and `-t` reports per-file and aggregate microsecond timings, so you can benchmark brute-force against Boyer-Moore-Horspool on your own files rather than on a synthetic benchmark.

It is deliberately not a grep replacement. There are no regular expressions, no case-insensitive matching, and **at most one match is reported per line**. If you want grep, use grep; if you want to see how different substring-search algorithms behave on real inputs, that's what this is for.

> **Status:** Experimental / proof-of-concept — use at your own risk.

<p align="center">
  <a href="https://github.com/PeteRichardson/greep/actions/workflows/ci.yml"><img src="https://github.com/PeteRichardson/greep/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI (Linux and Windows)"></a>
  <a href="https://github.com/PeteRichardson/greep/actions/workflows/macos.yml"><img src="https://github.com/PeteRichardson/greep/actions/workflows/macos.yml/badge.svg?branch=main" alt="macOS tests"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/PeteRichardson/greep" alt="License: MIT"></a>
</p>

<!-- 🖊 TODO: Add a release badge once there is a published release. -->

---

## Table of Contents

- [Features](#features)
- [Prerequisites](#prerequisites)
- [Installation](#installation)
- [Quick Start](#quick-start)
- [Usage](#usage)
- [Examples](#examples)
- [Exit Status](#exit-status)
- [Architecture](#architecture)
- [Known Limitations](#known-limitations)
- [Contributing](#contributing)
- [License](#license)

---

## Features

- **Swappable search algorithms** — `-a bf` (brute force) or `-a bmh` (Boyer-Moore-Horspool). Both are held to the same observable behavior by a cross-algorithm parity test, so `-a` is a performance choice, not a semantics choice.
- **Built-in timing instrumentation** — `-t` emits a per-file `#TIMING` line plus `#COMMAND` and `#TIMING_SUMMARY` lines with min/avg/max microseconds, bytes searched, match counts, and two throughput figures — search-only and wall-clock. Machine-readable, and on stderr so it never pollutes match output.
- **Parallel search, deterministic output** — files are searched on a pool of one thread per CPU core, but output is emitted in argument order, so results are deterministic regardless of which file finishes first. Directory walking overlaps the search: the first file is being searched while the rest of the tree is still being walked.
- **Size-aware file loading** — files under 1 GiB are read into memory; files at or above 1 GiB are memory-mapped.
- **Recursive directory search** — pass a directory and it is walked automatically. No `-r` flag needed.
- **Binary files don't corrupt your terminal** — a file with a NUL byte in its first 8 KiB reports `Binary file X matches` instead of writing raw bytes to stdout, as grep does.
- **grep-compatible exit status** — `0` matched, `1` no match, `2` error, so `greep ... && ...` works the way you'd expect.
- **Batch input** — `-f FILELIST` reads paths from a file, one per line.
- **Linux, macOS and Windows** — the test suite runs on all three in CI.

---

## Prerequisites

- **Rust toolchain** (`cargo`) — install via [rustup](https://rustup.rs).

Rust **1.85 or later** is required. This is declared as `rust-version` in
`Cargo.toml`, so Cargo enforces it rather than leaving you to discover it at a
compile error. The floor comes from the dependency tree — `clap` and
`assert_cmd` both require 1.85 — not from greep's own source.

No system libraries are needed. `clap`, `memmap2`, and `thiserror` are pulled in by Cargo.

---

## Installation

`greep` is not published to crates.io, so build it from source:

```sh
git clone https://github.com/PeteRichardson/greep.git
cd greep
cargo build --release
# Binary: ./target/release/greep
```

### Verify

```sh
./target/release/greep --version
```

```
greep 0.1.0
```

---

## Quick Start

<!-- 🖊 TODO: A terminal GIF here would be the single highest-ROI addition to this
     README. Record with `vhs` or QuickTime, save to docs/images/demo.gif, and
     uncomment:
<p align="center">
  <img src="docs/images/demo.gif" alt="greep demo" width="700">
</p>
-->

```sh
greep needle notes.txt
```

```
notes.txt:1 A needle in a haystack
notes.txt:3 needle needle needle
```

Output format is `path:line_number line`. Note that line 3 contains `needle`
three times but is reported once — see [Known Limitations](#known-limitations).

---

## Usage

```
Usage: greep [OPTIONS] [STRING] [FILES]...
```

### Arguments

| Argument | Description |
|----------|-------------|
| `STRING` | The literal string to search for. Required unless `-l` is given, and must not be empty. |
| `FILES...` | Files or directories to search. Directories are walked recursively. `-` is stdin. Defaults to stdin when omitted. |

### Options

| Flag | Description |
|------|-------------|
| `-a`, `--algorithm <ALGORITHM>` | Search algorithm code. One algorithm is used for the whole run. [default: `bf`] |
| `-f`, `--filelist <FILELIST>` | Read the file list from a file, one path per line. `#` comments and blank lines are skipped, a leading `~` expands, and each file is searched once — see [Search a list of files from a manifest](#search-a-list-of-files-from-a-manifest). Cannot be combined with positional `FILES`. |
| `--hidden` | Also search hidden files and directories (names beginning with `.`) encountered during a directory walk. Without it, dotfiles and dot-directories are skipped. |
| `-l`, `--list` | Print the available algorithm codes and exit. |
| `-t`, `--timing` | Print per-file `#TIMING` lines to stderr, then `#COMMAND` and `#TIMING_SUMMARY`. Independent of `-v`. |
| `-v`, `--verbose` | Print progress to stderr as files are processed. Independent of `-t`. |
| `-V`, `--version` | Print the version and exit. |
| `-h`, `--help` | Print help. |

### Algorithms

| Code | Algorithm |
|------|-----------|
| `bf` | Brute force (default) |
| `bmh` | Boyer-Moore-Horspool |

---

## Examples

### Search a single file

```sh
greep needle notes.txt
```

```
notes.txt:1 A needle in a haystack
notes.txt:3 needle needle needle
```

### Search several files at once

```sh
greep println src/main.rs notes.txt
```

```
src/main.rs:2     println!("hello");
```

Files are searched in parallel, but output is emitted in the order the files
were given, not the order the searches finish.

**Each file is searched once**, however many times it is named. `greep needle
a.txt ./a.txt`, or a directory together with a file inside it, prints each
match once. Two names are the same file when they resolve to the same real path,
so a symlink to a file counts as that file. The name printed is the first one
given. A path that does not exist is compared as written, and still reported as
an error.

### Search a directory tree

```sh
greep needle .
```

```
./notes.txt:1 A needle in a haystack
./notes.txt:3 needle needle needle
```

Directories are recursed automatically. Dotfiles and dot-directories are skipped,
so a `.secret.txt` alongside `notes.txt` is not searched. Pass `--hidden` to
search dotfiles and dot-directories, including `.git` in a Git checkout.
A hidden path named directly on the command line (or in a manifest) is searched
either way. An entry the walk cannot read is reported as an error (exit status
`2`), never skipped silently.

### Read from stdin

```sh
printf 'from stdin needle\n' | greep needle
```

```
/dev/stdin:1 from stdin needle
```

With no file arguments, `greep` reads `/dev/stdin`. The name is the same on
Windows, where greep reads the standard input stream instead of opening a file.

To search stdin together with files, name it as `-`:

```sh
printf 'from stdin needle\n' | greep needle notes.txt -
```

```
notes.txt:1 A needle in a haystack
notes.txt:3 needle needle needle
/dev/stdin:1 from stdin needle
```

To search a file whose name really is `-`, write it as `./-`. In a `-f`
manifest, a `-` line is always a file name.

### Compare algorithm performance

```sh
greep -t -a bmh needle notes.txt
```

```
notes.txt:1 A needle in a haystack
notes.txt:3 needle needle needle
#TIMING        0 notes.txt
#COMMAND greep -t -a bmh needle notes.txt
#TIMING_SUMMARY algorithm=bmh files=1 errors=0 matched=1 matches=2 bytes=66 min=0 avg=0 max=0 algo_mbps=0.0 wall_mbps=0.6 wall_us=107
```

The timing figures vary from run to run; everything else above is reproducible.

The `#TIMING_SUMMARY` fields:

| Field | Meaning |
|---|---|
| `algorithm` | The algorithm code that ran. |
| `files` | Files **searched**, including ones that failed to open. |
| `errors` | Files, directories and directory entries that could not be read. |
| `matched` | Files with at least one match. |
| `matches` | Matching lines across every file. Binary files count here even though their lines are never printed. |
| `bytes` | Bytes searched, summed over files that succeeded. |
| `min` / `avg` / `max` | Per-file search time in microseconds. |
| `algo_mbps` | `bytes` ÷ summed per-file search time. Excludes I/O and excludes parallelism, so it is the figure that compares algorithms. |
| `wall_mbps` | `bytes` ÷ elapsed run time. What you actually waited for, including walking, loading and every thread at once. |
| `wall_us` | Elapsed run time in microseconds, measured from after argument parsing. |

Both throughput figures use MB = 10⁶ bytes, and both are `0.0` when the run was
too short to measure. `algo_mbps` is the one to quote when comparing `bf` against
`bmh`, and `wall_mbps` is the one that answers "how fast was my search". On a
large run, parallelism can make `wall_mbps` the higher of the two. On a small
one, such as the run below, file loading and thread start-up make it the lower.

Searching greep's own source for `the` shows the difference between the
algorithms:

```sh
greep -t -a bf  the src/*.rs src/search/*.rs > /dev/null
greep -t -a bmh the src/*.rs src/search/*.rs > /dev/null
```

```
#TIMING_SUMMARY algorithm=bf files=8 errors=0 matched=8 matches=252 bytes=78044 min=3 avg=28 max=95 algo_mbps=345.3 wall_mbps=117.9 wall_us=662
#TIMING_SUMMARY algorithm=bmh files=8 errors=0 matched=8 matches=252 bytes=78044 min=2 avg=21 max=58 algo_mbps=464.5 wall_mbps=118.2 wall_us=660
```

Matches go to stdout; every `#`-prefixed line goes to stderr. Redirect one away
from the other to keep them separate:

```sh
greep -t -a bmh needle big.txt > matches.txt 2> timings.txt
```

### Trace which files are being processed

```sh
greep -v needle notes.txt
```

```
# Searching for 'needle'
# Processing file 0: notes.txt
notes.txt:1 A needle in a haystack
notes.txt:3 needle needle needle
```

With `-f`, `-v` also names each manifest line skipped as a comment, so a line
such as `#draft.txt` cannot quietly drop a file from the search:

```
# Skipping comment on line 4 of 'files.txt': #draft.txt
```

### Search a list of files from a manifest

```sh
greep -f files.txt needle
```

`files.txt` holds one path per line. This cannot be combined with positional file
arguments.

```
# Sources worth searching                 <- comments start with #
src/main.rs
src/options.rs
                                          <- blank lines are skipped
~/notes/scratch.txt                       <- a leading ~ expands to $HOME
src/main.rs                               <- a repeat is ignored
```

The rules, and their edges:

- **Blank lines are skipped.**
- **A line whose first non-blank character is `#` is a comment.** Only whole
  lines — a trailing `#` is *not* stripped, because `#` is legal in a filename
  and `notes#2.txt` has to stay openable. To list a file whose name really does
  begin with `#`, write it as `./#name`. `-v` names each comment line skipped.
- **A leading `~` or `~/` expands to `$HOME`.** Nothing else would expand it: a
  manifest is read by greep, not by your shell. `~user` is not supported and is
  left alone, as is a `~` anywhere but the start.
- **Each file is searched once**, as for [positional
  arguments](#search-several-files-at-once): a repeated line, two spellings of
  one file (`~/a.txt` and `$HOME/a.txt`, `a.txt` and `./a.txt`), or a directory
  listed with a file inside it. The surviving order is first-seen.
- **Leading whitespace is not stripped from a path**, since it is legal in a
  filename. Indent comments freely; don't indent paths.

---

## Exit Status

`greep` follows grep's convention, so it composes with shell conditionals:

| Code | Meaning |
|------|---------|
| `0` | At least one match was found. |
| `1` | No matches were found. |
| `2` | An error occurred (unreadable file, directory or directory entry, bad argument, unknown algorithm). |

An error outranks a match: a run that both matched something and failed to open
another file exits `2`.

```sh
# Distinguishes "no match" from "the file was missing"
greep needle nope.txt; echo "exit=$?"
```

```
error: nope.txt: No such file or directory (os error 2)
exit=2
```

---

## Architecture

```mermaid
flowchart TD
    A["main.rs — orchestration, output, exit status"] --> B["options.rs — clap Args, resolve()"]
    B --> C["filelist.rs — read_filelist, walk"]
    A --> C
    A --> H["pool.rs — run_ordered()"]
    A --> D["loader.rs — read vs mmap"]
    A --> E["search/mod.rs — SearchAlgorithm trait + registry"]
    B --> D
    B --> E
    E --> F["brute_force.rs — Bf"]
    E --> G["horspool.rs — Bmh"]
```

| Module | Responsibility |
|--------|----------------|
| `src/main.rs` | Wiring the walk to the worker pool, buffered output, timing summary, exit status. |
| `src/pool.rs` | `run_ordered()` — a fixed pool of worker threads that hands results back in job order. |
| `src/options.rs` | `clap`-derived `Args`, `AppError`, and `resolve()` — validates the algorithm and picks the file source. |
| `src/filelist.rs` | Reading a `-f` manifest, and `walk()` — a lazy, depth-first directory walk. |
| `src/loader.rs` | `load()` — reads files under 1 GiB, memory-maps files at or above it. |
| `src/search/` | The `SearchAlgorithm` trait, the code registry, and the two implementations. |

The pool runs one worker per CPU core, so the thread count does not grow with
the file count. Results are emitted in walk order, and each file's matches are
written out and freed as soon as every earlier file is done — which is what
makes output deterministic. At most two results per worker are ever dispatched
but not yet emitted, so match text never accumulates across the run, even when
one slow file holds up the files behind it.

---

## Known Limitations

These are current, verified behaviors rather than hypotheticals. Each links to its tracking issue where one exists.

- **At most one match reported per line.** A line containing the search string three times is printed once. Both algorithms behave this way by design.
- **Literal strings only.** No regular expressions, no case-insensitive matching, no word-boundary matching. There is no `-i`, `-w`, `-c`, `-q`, or `-n`.
- **An empty search string is an error, not a wildcard.** `grep ""` matches every line; `greep ""` exits `2` with `error: search string must not be empty`. Rejecting it was chosen over silently matching nothing, which is what it used to do.
- **Binary detection has a bounded window and no override.** Only the first 8 KiB of a file is inspected for a NUL byte, so a file that turns binary later is treated as text. There is also no `grep -a`/`--text` equivalent to force a binary file to print its matching lines.
- **A search string containing a newline never matches.** Search is line-scoped and no line contains a newline, so both algorithms agree on this and exit `1`.
- **Text is assumed to be UTF-8.** The search string must be valid UTF-8; anything else is rejected with exit `2`. A matching line that is not valid UTF-8 is still found, but each invalid byte sequence is printed as `�`, so the output is not byte-for-byte the input.
- **On Windows, redirected stdin has two differences.** It is always read into memory, even at 1 GiB or more, and a stdin that cannot be read is treated as empty input (exit `1`) instead of an error.
- **Symlinks and special files inside a directory are skipped silently** ([#24](https://github.com/PeteRichardson/greep/issues/24)). This matches `grep -r`'s default. Special files are sockets, FIFOs and device nodes. Note the asymmetry: a symlink passed *explicitly* as an argument **is** followed — only the directory walk skips them.
- **A `-f` manifest must be valid UTF-8** ([#39](https://github.com/PeteRichardson/greep/issues/39)). Paths given as arguments or found by the directory walk keep their exact bytes, so non-UTF-8 filenames work. A manifest is read line-by-line as text, so a non-UTF-8 path *inside* one fails the whole read with "stream did not contain valid UTF-8". This is a loud error rather than the silent mangling it replaced.

<!-- 🖊 TODO: Review this list — it was assembled from open issues and verified by
     running the binary, but you may want to cut items you consider out of scope
     rather than defects, or add trade-offs a reader should know that aren't
     tracked as issues. -->

---

## Contributing

There is no `CONTRIBUTING.md` yet. In the meantime:

```sh
git clone https://github.com/PeteRichardson/greep.git
cd greep
cargo test                          # unit + integration tests
cargo clippy --all-targets          # lints
cargo fmt --check                   # formatting
```

CI runs these on Linux and Windows for every pull request. The default clippy
lints must pass; the `pedantic` ones are advisory. The macOS tests run after a
merge to `main`, because hosted macOS runners are often unavailable.

Please open an issue before starting significant work. Findings from repository
audits are tracked as GitHub issues with `severity:`, `effort:`, and `category:`
labels.

---

## License

Licensed under the **MIT License** — see [LICENSE](LICENSE) for the full text.

Copyright © 2021–2026 Pete Richardson.
