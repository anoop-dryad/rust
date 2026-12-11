# textstat

A command-line **text-analysis** tool, in Rust. Point it at a file or a directory and
get character / word / line counts plus the top-K most frequent words (stop-words
filtered). Analyses a directory's files **in parallel**.

Built as a learning project to exercise Rust end-to-end: modules, a custom error type,
iterators, collections, a real `clap` CLI, proper exit codes, concurrency, and tests.

```bash
textstat ./notes.txt --top 5
textstat ./docs                 # analyses every file in the directory, in parallel
```

> Verified against the actual source (Rust edition 2024, `clap` 4.6.10). Full design
> reasoning is in [`ADR.md`](./ADR.md).

---

## What it does

- **Counts** characters, words, and lines.
- **Word frequency** — normalizes words (strip punctuation, lowercase), skips common
  stop-words, and reports the **top-K** most frequent, with a deterministic tie-break.
- **Directory mode** — analyses every file in a directory concurrently (one thread per
  file), returning results sorted by path.

---

## Architecture

A **lib + binary** crate: the analysis is a reusable library; `main.rs` is a thin CLI over it.

```
src/
├── lib.rs      # run / run_dir / get_files, re-exports the public API
├── stats.rs    # TextStats — the core domain type (counts + word frequency)
├── errors.rs   # AppError — the crate's error type (+ From<io::Error> for `?`)
└── main.rs     # clap CLI, exit codes, printing (the only I/O + presentation layer)
```

- **`TextStats`** (in `stats`) — private fields + getters; built only via
  `TextStats::analyze(content)`, so its counts always agree with the text.
- **`AppError`** (in `errors`) — a concrete error enum implementing `Display` + `Error`
  with `From<std::io::Error>`, so fallible I/O propagates with `?`.
- **`lib.rs`** — orchestrates: reads files, runs analysis, fans directory work out to
  threads. `pub use` flattens the API to `textstat::TextStats` / `textstat::AppError`.
- **`main.rs`** — the only part that knows about `clap`, `ExitCode`, and `println!`.

---

## The analysis pipeline (`TextStats::analyze`)

```
content: &str
   │
   ├── chars().count()            → char_count
   ├── split_whitespace().count() → word_count
   ├── lines().count()            → line_count
   └── build_word_frequency()     → HashMap<String, usize>
          │
          for each word:  normalize (strip non-alphanumeric, lowercase)
                          skip if empty or a stop-word
                          *map.entry(word).or_insert(0) += 1
```

`top_k_words(k)` then sorts the frequency map — **count descending, then alphabetically**
for ties — and takes the first `k`. The tie-break makes the output **deterministic** (a
`HashMap` has no inherent order), which is what makes it testable.

---

## Parallel directory processing (fan-in)

`run_dir` analyses each file on its own thread and collects the results through one `mpsc`
channel — a **fan-in** pattern:

```
   get_files(dir) ──► [ file1, file2, file3, ... ]
                            │
          ┌─────────────────┼─────────────────┐
          ▼                 ▼                 ▼
    thread(file1)     thread(file2)     thread(file3)     ← one thread PER file
    read + analyze    read + analyze    read + analyze       (the WORK is in the senders)
          │ tx.send         │ tx.send         │ tx.send
          └─────────────────┼─────────────────┘
                            ▼
                   mpsc channel  (fan-in)
                            │
                            ▼
           rx.into_iter().collect()   ← main thread collects (blocks until all senders drop)
                            │
                   sort_unstable_by path   ← deterministic output order
```

Key points:
- `tx.clone()` per thread; **`drop(tx)`** closes the original so `rx.into_iter()` ends once
  every clone is gone. The blocking `collect()` *is* the "wait for all work" — no explicit
  `join` needed (the receiver does the waiting).
- Results are **sorted by path** before returning — threads finish in arbitrary order, so
  without the sort the output would be non-deterministic.

**Limitation (and the reason the `threadpool` project exists):** this spawns **one thread
per file**. A directory with thousands of files means thousands of OS threads — resource
exhaustion and scheduler thrash. A thread pool (fixed workers draining a queue) is the
fix. textstat is fan-**in** (work in senders, one collector); `threadpool` is fan-**out**
(work in receivers, many workers).

---

## CLI

```
textstat <PATH> [--top N]

Arguments:
  <PATH>            file or directory to analyze (positional, required)

Options:
  -t, --top <N>     number of top words to display [default: 2]
  -h, --help        print help
  -V, --version     print version
```

- **`--top` is validated** (1–10) by a custom parser — `usize` has no built-in `.range()`,
  so a small `fn(&str) -> Result<usize, String>` enforces the bound and returns the exact
  `usize` the field needs.
- `main` branches on `Path::new(path).is_dir()` → `run_dir` for a directory, `run` for a
  single file, and prints a summary + top-K per file (paths printed with `.display()`).

### Exit codes

A CLI must tell the shell/CI what happened — stderr is for humans, the exit code is for
machines:

| Code | Meaning | Who sets it |
|-----:|---------|-------------|
| `0` | success | `ExitCode::SUCCESS` |
| `1` | runtime error (file/dir unreadable) | our `ExitCode::FAILURE` (after printing to stderr) |
| `2` | bad argument (e.g. `--top 0`) | `clap` (its usage-error code) |

```bash
textstat ./missing ; echo $?     # → 1
textstat ./docs --top 99 ; echo $?   # → 2  (clap rejects it)
```

---

## Testing

- **Unit tests** (`#[cfg(test)] mod unit_tests`) for the pure logic — in `stats`:
  `test_word_frequency`, `test_normalize` (a data-driven table), and
  `stop_words_filtered_regardless_of_case`; in `lib`: `test_get_files`.
- **Integration tests** (`tests/integration.rs`) hit the public API —
  `analyze_count_correctly`, `empty_string`, `multiple_lines`, `test_top_n`.
- **Non-brittle assertions** — e.g. `get_files("./src").is_ok_and(|v| !v.is_empty())`
  rather than an exact `len() == 4`, so adding a file to `src/` doesn't break the test.
  Deterministic `top_k_words` output is what makes `test_top_n`'s ordering assertion stable.

A `Makefile` wraps the dev loop:
```bash
make check     # fmt-check + lint (clippy -D warnings) + test
make fmt       # cargo fmt
make run       # check, then run
# also: make lint | test | build | clean
```

---

## Design notes

Full design reasoning and alternatives are in [`ADR.md`](./ADR.md) — including the custom
`AppError` + `From<io::Error>` for `?`, the deterministic top-K + output sort, the
thread-per-file fan-in and its scaling limit, `clap`'s custom `value_parser` (why not
`.range()` for `usize`), and the `ExitCode` three-code scheme.
