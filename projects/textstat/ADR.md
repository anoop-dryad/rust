# ADR-001: textstat — Design Decisions

- **Status:** Accepted — v1 complete
- **Scope:** `textstat` crate — a text-analysis CLI (counts, word frequency, parallel directory processing).
- **Context:** A learning project to go deep on Rust fundamentals end-to-end: modules, ownership, a custom error type, iterators, collections, testing, a real CLI, and a first taste of concurrency. Built as a lib + binary so the analysis logic is reusable and the CLI is a thin shell over it.

> **Note:** verified against the actual source (Rust edition 2024, `clap` 4.6.10).

---

## Context

`textstat` analyses text — a single file or a whole directory — and reports character / word / line counts plus the top-K most frequent words (with stop-words filtered out). It's small enough to understand fully, but real enough to exercise the whole Rust toolchain: error handling, modules, iterators, generics-free trait use, concurrency, `clap`, and tests.

---

## Decisions

### 1. A **lib + binary** crate (reusable logic + thin CLI)

**Decision:** The analysis lives in a library (`src/lib.rs` + modules); the binary (`src/main.rs`) is a thin orchestrator that parses args and prints.

**Rationale:** The *value* is the analysis (`TextStats`, `run`, `run_dir`) — it should be callable from tests, other binaries, or a future web handler, not trapped behind a `main`. The CLI is just one front-end. This is the opposite end of the spectrum from `threadpool` (a pure library): textstat is an **application** whose CLI *is* the product, but it still keeps a clean library core.

**Principle:** keep I/O and presentation (`main.rs`) separate from domain logic (`lib.rs` + modules). `main` is the only part that knows about `clap`, `ExitCode`, and `println!`.

---

### 2. Module structure: `stats`, `errors`, and the `lib` orchestrator

**Decision:**
```
src/
├── lib.rs      // run / run_dir / get_files + re-exports
├── stats.rs    // TextStats — the core domain type
├── errors.rs   // AppError — the crate's error type
└── main.rs     // clap CLI, exit codes, printing
```
`lib.rs` declares the modules and **re-exports** the public API:
```rust
mod errors;
mod stats;
pub use errors::AppError;
pub use stats::TextStats;
```

**Rationale:** `pub use` flattens the API — callers write `textstat::TextStats`, not `textstat::stats::TextStats`. The module path is an implementation detail; the re-export is the public contract. Each module has one responsibility: `stats` computes, `errors` defines failure, `lib` orchestrates I/O + concurrency.

---

### 3. `TextStats` is the core domain type — private fields + getters

**Decision:**
```rust
#[derive(Debug)]
pub struct TextStats {
    char_count: usize,
    word_count: usize,
    line_count: usize,
    word_frequency: HashMap<String, usize>,
}
impl TextStats {
    pub fn char_count(&self) -> usize { self.char_count }
    // ... word_count(), line_count() ...
    pub fn analyze(content: &str) -> Self { /* compute all fields */ }
}
```

**Rationale — encapsulation.** Fields are private; read access goes through getters. Callers can't put the struct in an inconsistent state (e.g. a `char_count` that disagrees with the text). `analyze(content: &str) -> Self` is the single constructor — there's no way to build a `TextStats` except by analysing real content, so the invariants always hold. Counts use `usize` because they come from `.count()`/`.len()` and feed `Vec`/`take`, avoiding casts.

---

### 4. A custom error type `AppError` with `From<io::Error>` — to enable `?`

**Decision:**
```rust
#[derive(Debug)]
pub enum AppError { Io(std::io::Error) }   // one variant today

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self { AppError::Io(e) => write!(f, "I/O error: {e}") }
    }
}
impl std::error::Error for AppError {}
impl From<std::io::Error> for AppError {        // lets `?` convert io::Error → AppError
    fn from(e: std::io::Error) -> Self { AppError::Io(e) }
}
```
So `run` can write:
```rust
let contents = fs::read_to_string(path)?;   // io::Error auto-converts to AppError
```

**Rationale:** The `?` operator auto-converts the error via `From`. Implementing `From<io::Error> for AppError` is what lets `?` turn an `io::Error` into our `AppError` for free. Implementing `Display` + `Error` makes it a well-behaved error type (printable, usable as `dyn Error`).

**Alternative considered:** `Box<dyn Error>` as the error type. Rejected for the library API: a concrete `AppError` enum lets callers **match** on failure kinds and is self-documenting, where `Box<dyn Error>` erases the type. (`Box<dyn Error>` is fine for a quick `main`, but a library should name its errors.)

---

### 5. Word frequency: `HashMap` + normalization + stop-word filtering (`HashSet`)

**Decision:** Build a `HashMap<String, usize>` of word → count, after normalizing each word and skipping stop-words:
```rust
fn normalize(word: &str) -> String {
    word.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}
fn stop_words() -> HashSet<&'static str> {
    ["a", "for", "of", "the", "is", "and", "or"].into_iter().collect()
}
// in build_word_frequency: skip empty + stop words, then *map.entry(word).or_insert(0) += 1;
```

**Rationale:**
- **Normalize** so `"The"`, `"the,"`, and `"the"` all count as one word — strip non-alphanumerics, lowercase.
- **Stop-words in a `HashSet`** for O(1) membership checks (`&'static str` entries — no allocation, they live in the binary).
- **`entry(k).or_insert(0) += 1`** is the idiomatic "increment-or-create" for a counter map — one lookup instead of contains + insert.

---

### 6. Deterministic top-K with a tie-break

**Decision:**
```rust
pub fn top_k_words(&self, k: usize) -> Vec<(String, usize)> {
    let mut freq_tuple: Vec<(String, usize)> = self
        .word_frequency
        .iter()
        .map(|(word, count)| (word.clone(), *count))
        .collect();
    freq_tuple.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));  // count desc, then word asc
    freq_tuple.into_iter().take(k).collect()
}
```

**Rationale:** A `HashMap` has **no order**, so iterating it directly gives non-deterministic output. The sort imposes a **total order**: by count descending, then — for ties — alphabetically. That tie-break makes the output **reproducible** (same input → same top-K every time), which matters for tests (`test_top_n` asserts the first word) and for not confusing users. Because the comparator fully breaks ties (words are unique), **`sort_unstable_by`** is correct and slightly faster than `sort_by` — stability buys nothing when no two elements compare equal. Both `top_k_words` and `run_dir`'s path sort (Decision 8) use `sort_unstable_by`, consistently.

---

### 7. Parallel directory processing: thread-per-file + `mpsc` fan-in

**Decision:**
```rust
pub fn run_dir(path: &str) -> Result<Vec<(PathBuf, TextStats)>, AppError> {
    let files = get_files(path)?;
    let (tx, rx) = mpsc::channel();
    for file in files {
        let tx = tx.clone();
        thread::spawn(move || {
            if let Ok(content) = fs::read_to_string(&file) {
                tx.send((file, TextStats::analyze(&content))).unwrap();
            }
        });
    }
    drop(tx);                       // close the original sender so rx ends
    Ok(rx.into_iter().collect())    // main thread collects until all senders drop
}
```

**Rationale — fan-in.** Each file is analysed on its own thread (the **work is in the senders**); results flow back through one `mpsc` channel to the main thread, which collects. `tx.clone()` gives each thread its own sender; `drop(tx)` closes the original so `rx.into_iter()` terminates once every clone is gone. The main thread needs **no explicit join** — the blocking `rx.into_iter().collect()` *is* the wait (it ends only when all senders have dropped).

**Known limitation (the seed for `threadpool`):** this spawns **one thread per file**. For a directory with thousands of files that's thousands of OS threads — resource exhaustion and scheduler thrash. A **thread pool** (fixed workers draining a queue) is the fix; that's exactly what the sibling `threadpool` project builds. textstat is fan-**in** (work in senders, one collector); threadpool is fan-**out** (work in receivers, many workers).

---

### 8. Deterministic `run_dir` output — return order is part of the contract

**Decision:** Sort the collected results by path before returning:
```rust
results.sort_unstable_by(|a, b| a.0.cmp(&b.0));
```

**Rationale:** Threads finish in arbitrary order, so `rx.into_iter().collect()` yields results in **thread-arrival order** — non-deterministic. A function returning a `Vec` in unstable order is a trap for callers (tests, diffs, reproducibility). Sorting inside `run_dir` makes the contract *"results come back sorted by path,"* hiding the threading detail that produced the scramble. `sort_unstable_by` again — paths are unique, so no stability needed. (std's own `read_dir` documents that its order is unspecified — the lesson: never return an order a caller can't rely on without saying so.)

---

### 9. `clap` (derive) CLI: positional path + validated `--top`

**Decision:**
```rust
#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Path to a file or directory to analyze
    path: String,                                   // positional, required
    #[arg(short, long, default_value_t = 2, value_name = "N", value_parser = at_least_one)]
    top: usize,                                     // --top / -t, defaults to 2
}
fn at_least_one(s: &str) -> Result<usize, String> {
    let n: usize = s.parse().map_err(|_| format!("`{s}` isn't a number"))?;
    if (1..=10).contains(&n) { Ok(n) } else { Err("must be in the range 1 .. 10".into()) }
}
```

**Rationale:**
- **Positional `path`** — the primary input is positional (like `cat file`), not `--path`. `--top` is a modifier, so it's a flag.
- **Doc comments become `--help` text** (the derive idiom), so the help is one source of truth with the code.
- **Custom `value_parser`** instead of `.range(..)` because **`usize` has no `.range()`** — the ranged value-parser only backs the fixed-width integer types (`u8..i64`); `usize`/`isize` resolve through `FromStr`, which has no range. So a small `fn(&str) -> Result<usize, String>` validates the bound and returns the exact `usize` the field needs (no cast).

---

### 10. `ExitCode` for a well-behaved CLI

**Decision:** `fn main() -> ExitCode`, returning `ExitCode::FAILURE` on a runtime error (after printing it to stderr), `ExitCode::SUCCESS` otherwise.

**Rationale:** **stderr is for humans; the exit code is for machines.** A CLI that prints an error but exits `0` lies to every script, CI step, and `&&` chain that runs it. textstat has three exit codes, three layers:
- **0** — success,
- **1** — a runtime failure (file/dir unreadable) — our `ExitCode::FAILURE`,
- **2** — a bad argument — `clap` sets this (its own usage-error code).

`ExitCode` + manual `eprintln!` (rather than a `Result`-returning `main`) is chosen so the error prints via our `Display` impl, not the uglier `Debug` form a `Result`-main would use.

---

### 11. `path.display()` for printing paths

**Decision:** Print paths with `path.display()`, not `{:?}`.

**Rationale:** `Path`/`PathBuf` **deliberately don't implement `Display`** — OS paths aren't guaranteed UTF-8, so there's no lossless `Display`. `{:?}` "works" but gives quoted debug output (`"./a/b.txt"`); `.display()` is the lossy-but-human adapter built for exactly this, giving clean user-facing output.

---

### 12. Error-handling policy: `?`/`Result` for expected failures, `unwrap` only for invariants

**Decision:** Fallible I/O propagates with `?` into `AppError`; `.unwrap()` is reserved for "can't fail here" spots (e.g. `tx.send(...).unwrap()` while the receiver is alive).

**Rationale:** The same policy as threadpool — **recoverable/expected failure** (a file that won't open) is handled and surfaced to the user; a **broken invariant** (a send that can only fail if the receiver is already gone) uses `unwrap`, where a panic is the right response to a bug. Upgrading those `unwrap`s to `.expect("why")` documents the invariant.

---

### 13. Testing: unit + integration, data-driven, non-brittle

**Decision:** Unit tests inside modules (`#[cfg(test)] mod unit_tests`) — in `stats`: `test_word_frequency`, `test_normalize` (a data-driven table), `stop_words_filtered_regardless_of_case`; in `lib`: `test_get_files`. Plus a `tests/integration.rs` file exercising the public API: `analyze_count_correctly`, `empty_string`, `multiple_lines`, `test_top_n`. A `Makefile` wraps the dev loop (`make check` = `fmt-check` + `lint` + `test`; also `fmt`, `lint`, `run`, `build`, `clean`).

**Rationale:** Unit tests cover pure logic (a data-driven table for `normalize` cases; stop-word filtering across case/punctuation). A test like `get_files("./src").is_ok_and(|v| !v.is_empty())` is **robust** — it won't break when a file is added to `src/`, unlike an exact `len() == 4` assertion (a brittle test is worse than no test — it fails for the wrong reasons). Deterministic `top_k_words` (Decision 6) is what makes `test_top_n`'s ordering assertion *assertable* at all. Integration tests live in `tests/` so they hit the crate the way a real consumer would (through the public API only).

---

## Consequences / Known limitations

1. **Thread-per-file doesn't scale** (Decision 7) — thousands of files → thousands of threads. → the `threadpool` project is the fix; textstat could be retrofitted to submit files to a pool.
2. **Whole-file read into memory** — `fs::read_to_string` loads each file fully; very large files could be streamed line-by-line instead.
3. **Fixed English stop-word list** — small and hard-coded; could be configurable or language-aware.
4. **Normalization is simple** — strips all non-alphanumerics and lowercases; doesn't handle contractions, hyphenation, or Unicode normalization forms.

---
