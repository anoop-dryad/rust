# Idiomatic Rust Error Handling — Reference

A keep-around reference for writing error types. There are THREE legitimate
approaches; which is "idiomatic" depends on library vs application.

## Quick decision guide

| Situation | Use |
|---|---|
| A LIBRARY others depend on | a custom enum, usually via **thiserror** (precise, matchable) |
| An APPLICATION / CLI (top level) | **anyhow** (quick, "any error", good context) |
| Learning / no dependencies allowed | **hand-written** enum + From impls |

Rule of thumb: **libraries define precise error types** (callers need to match on
what failed); **applications use anyhow** (they mostly just report and exit).
A tool like textstat can go either way — hand-written or thiserror for the library
part, anyhow if it were purely an app.

================================================================================
# APPROACH 1 — Hand-written (no dependencies)
# Understand this first: it's what thiserror GENERATES.
================================================================================

```rust
use std::fmt;

// The error type: one enum, one variant per category of failure.
#[derive(Debug)]
pub enum AppError {
    Io(std::io::Error),            // wraps the underlying error (preserves detail)
    Parse(std::num::ParseIntError),
    EmptyInput,                     // our own validation failure, carries no data
    NotFound { path: String },      // struct-style variant with context
}

// 1. Display — the human-readable message (what `{}` / eprintln! shows).
//    NOT derivable; you write it. This is your user-facing error text.
impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Io(e) => write!(f, "I/O error: {e}"),
            AppError::Parse(e) => write!(f, "invalid number: {e}"),
            AppError::EmptyInput => write!(f, "input was empty"),
            AppError::NotFound { path } => write!(f, "not found: {path}"),
        }
    }
}

// 2. std::error::Error — marks this as a "real" error type. The `source()`
//    method lets callers walk the chain of underlying causes. Implementing this
//    is what makes AppError usable as `Box<dyn Error>` and by the wider ecosystem.
impl std::error::Error for AppError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AppError::Io(e) => Some(e),       // the io::Error is the underlying cause
            AppError::Parse(e) => Some(e),
            _ => None,                         // these have no deeper cause
        }
    }
}

// 3. From impls — let `?` AUTO-CONVERT underlying errors into AppError.
//    This is why `fs::read_to_string(path)?` works in a fn returning AppError.
impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e)
    }
}
impl From<std::num::ParseIntError> for AppError {
    fn from(e: std::num::ParseIntError) -> Self {
        AppError::Parse(e)
    }
}

// Usage — body is clean; ? converts each error via the From impls above:
pub fn run(path: &str) -> Result<String, AppError> {
    let contents = std::fs::read_to_string(path)?;   // io::Error -> AppError
    if contents.trim().is_empty() {
        return Err(AppError::EmptyInput);            // our own variant, made by hand
    }
    Ok(contents)
}
```

The three traits an idiomatic error type implements:
- **Debug** (derive it) — for `{:?}` and so `?`/unwrap can print it.
- **Display** (write by hand) — the human message.
- **std::error::Error** (impl it) — makes it a first-class error (source chain,
  works as Box<dyn Error>, integrates with the ecosystem).
Plus **From** impls so `?` converts. That's the full idiomatic hand-written type.

TWO ways a variant is created (recap):
- automatically via `?` + From  (Io, Parse — converting OTHERS' errors)
- manually via `return Err(...)` (EmptyInput — YOUR OWN validation)

================================================================================
# APPROACH 2 — thiserror (the LIBRARY standard)
# Generates everything in Approach 1 from annotations. Add to Cargo.toml:
#   cargo add thiserror
================================================================================

```rust
use thiserror::Error;

#[derive(Debug, Error)]              // Error derive generates Display + Error impls
pub enum AppError {
    #[error("I/O error: {0}")]       // the Display message; {0} = the wrapped value
    Io(#[from] std::io::Error),      // #[from] GENERATES the From<io::Error> impl

    #[error("invalid number: {0}")]
    Parse(#[from] std::num::ParseIntError),

    #[error("input was empty")]
    EmptyInput,                      // no data, no #[from] — made via return Err

    #[error("not found: {path}")]    // named fields referenced by name
    NotFound { path: String },
}

// Usage is IDENTICAL — thiserror generated the Display, Error, and From impls:
pub fn run(path: &str) -> Result<String, AppError> {
    let contents = std::fs::read_to_string(path)?;   // #[from] makes this work
    if contents.trim().is_empty() {
        return Err(AppError::EmptyInput);
    }
    Ok(contents)
}
```

What the annotations do:
- `#[derive(Error)]` — generates the `Display` and `std::error::Error` impls.
- `#[error("...")]` — the Display text for that variant. `{0}` = first tuple field;
  `{name}` = a named field.
- `#[from]` — generates `impl From<ThatError> for AppError` (so `?` converts).

thiserror is the de-facto standard for LIBRARY error types: precise, matchable by
callers, minimal boilerplate. It adds NO runtime cost and NO deps to YOUR callers
(it's a compile-time derive). This is what you'd use for textstat's library.

================================================================================
# APPROACH 3 — anyhow (the APPLICATION standard)
# For app/CLI top-level code where you don't need to match on error type.
#   cargo add anyhow
================================================================================

```rust
use anyhow::{Context, Result};       // anyhow::Result<T> = Result<T, anyhow::Error>

// No error type to define — anyhow::Error holds ANY error. `?` just works on
// anything that implements std::error::Error.
pub fn run(path: &str) -> Result<String> {
    let contents = std::fs::read_to_string(path)
        .context(format!("failed to read {path}"))?;   // .context adds a message
    if contents.trim().is_empty() {
        anyhow::bail!("input was empty");               // bail! = early return error
    }
    Ok(contents)
}

fn main() -> Result<()> {            // main can return anyhow::Result!
    let out = run("file.txt")?;      // any error prints with its context chain
    println!("{out}");
    Ok(())
}
```

anyhow strengths:
- Zero error-type boilerplate — great for apps where you just report & exit.
- `.context("...")` attaches helpful messages, building an error CHAIN:
    Error: failed to read file.txt
    Caused by: No such file or directory (os error 2)
- `main() -> anyhow::Result<()>` lets you use `?` in main and auto-print errors.

anyhow weakness (why NOT for libraries):
- Callers CAN'T match on specific error kinds — it's "some error". A library should
  give its users precise, matchable errors; an app usually just needs to report.

================================================================================
# THE GUIDANCE (what to actually reach for)
================================================================================

- **Library code** (code others import — e.g. textstat's lib.rs):
  thiserror custom enum. Callers can match on AppError::Io vs AppError::Parse.
  (Or hand-written if you want zero deps.)

- **Application / CLI top level** (main.rs, a binary):
  anyhow. Quick, good context messages, report-and-exit.

- **A tool that is BOTH** (like textstat — a lib + a thin binary):
  thiserror for the LIBRARY's AppError (precise, testable), and the thin main.rs
  can use anyhow OR just match on the lib's AppError. Common real pattern:
  lib -> thiserror; binary -> anyhow.

- **Learning / no deps**: hand-written. Always understand this first — it's what
  thiserror generates. Don't cargo-cult thiserror without knowing the From/Display
  mechanics underneath.

Never:
- `.unwrap()` / `.expect()` everywhere in production (each is a potential panic).
  Fine in tests, prototypes, and when a failure is truly impossible (document why).
- Overengineer: a 50-line tool doesn't need a 10-variant error enum. Add variants
  as real failure modes appear.

================================================================================
# References (verify — versions change; check docs.rs for current)
================================================================================
- Book Ch. 9 Error Handling: https://doc.rust-lang.org/book/ch09-00-error-handling.html
- std::error::Error: https://doc.rust-lang.org/std/error/trait.Error.html
- thiserror: https://docs.rs/thiserror
- anyhow:    https://docs.rs/anyhow
(Links unverified this session — no live search. thiserror/anyhow are versioned
crates; check docs.rs for the current major version before `cargo add`.)
