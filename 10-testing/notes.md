# 10 — Testing

> Layer 10. Status: **DONE** (unit tests, assertions, integration tests, organization).
> Built-in to cargo — no framework to install. Makes `make test` do real work.
> Feeds textstat (unit tests in modules + integration tests of the public API).

---

## TL;DR

- Testing is BUILT IN: `cargo test`, `#[test]`, `#[cfg(test)]` — no pytest to install.
- Unit tests live INSIDE the file in `#[cfg(test)] mod tests` + `use super::*`;
  they see PRIVATE items (same module = inside the privacy boundary).
- Integration tests live in a top-level `tests/` folder; each file is a SEPARATE
  crate that depends on yours, so it sees only `pub` (like an external consumer).
- `#[cfg(test)]` = conditional compilation — test code is EXCLUDED from the shipped
  binary (zero weight in release).
- A test passes if it doesn't panic; fails if it panics (or returns Err).
- Keep tests GREEN: a failing test target can stop cargo before later targets run.

=====================================================================
# CHECK 1 — Writing & running unit tests
=====================================================================

```rust
pub fn double(n: i32) -> i32 { n * 2 }

#[cfg(test)]            // only compiled during `cargo test`
mod tests {
    use super::*;      // import parent module's items (Layer 9 modules)

    #[test]            // marks a test; passes if it doesn't panic
    fn doubles() {
        assert_eq!(double(4), 8);
    }
}
```
Run: `cargo test` (or `cargo test -p <pkg>`).

- **#[test]** — cargo finds & runs every one. No args, usually no return.
- **#[cfg(test)]** — conditional compilation: the whole mod is compiled ONLY for
  `cargo test`, excluded from normal builds -> zero weight in the shipped binary.
- **use super::*** — the test module is a CHILD; it imports the parent's items.

## Assertion macros
```rust
assert!(cond);           // true?
assert_eq!(left, right); // equal? SHOWS both values on failure:
                         //   left: 20   right: 30   <- why you use this over assert!(a==b)
assert_ne!(left, right); // not equal?
```

## #[should_panic] — test that something SHOULD panic
```rust
#[test]
#[should_panic]                         // passes BECAUSE it panics
fn negatives_panic() { double(-10); }   // (if double panics on negatives)

#[test]
#[should_panic(expected = "negative")]  // also check the panic message contains this
fn checks_message() { double(-10); }
```

## Result-returning tests (use ? inside)
```rust
#[test]
fn parses() -> Result<(), std::num::ParseIntError> {
    let n: i32 = "42".parse()?;   // ? works because the test returns Result
    assert_eq!(n, 42);
    Ok(())                        // must end with Ok(()) to signal success
}
```
Passes on Ok, fails on Err. Cleaner than .unwrap() when a test does several
fallible steps. (An invalid input like "42ab" makes ? return Err -> test fails
with the error, e.g. ParseIntError { kind: InvalidDigit }.)

=====================================================================
# CHECK 2 — Unit vs Integration tests, organization
=====================================================================

Two kinds, different places, different access:

| | Unit test | Integration test |
|---|---|---|
| Location | in `src/`, `#[cfg(test)] mod tests` | top-level `tests/` folder |
| Sees | PRIVATE items (same module) | only `pub` (separate crate) |
| Purpose | internal logic in isolation | public API as a consumer uses it |
| #[cfg(test)] | needed | NOT needed (tests/ is test-only already) |

```
pkg/
├── src/
│   └── lib.rs         # pub fn + #[cfg(test)] mod tests  (unit tests)
└── tests/             # TOP-LEVEL, next to src/ (not inside it)
    └── integration.rs # each file = its own test crate
```
```rust
// tests/integration.rs
use testing::double;   // import YOUR crate by name, like an external user

#[test]
fn works_from_outside() { assert_eq!(double(5), 10); }

// use testing::secret_helper;   // ERROR[E0603]: private — integration can't see it
```

**Why integration can't see private items:** each file in `tests/` compiles as a
SEPARATE crate that depends on yours. It's outside your module tree, so only `pub`
is visible — exactly like a real consumer. A unit test, living INSIDE the module,
is within the privacy boundary and sees everything.

**Integration tests require a lib.rs** (a library crate) — there must be a public
API to `use`. A binary-only (main.rs) crate has no importable API. (Another reason
textstat wants the lib.rs restructure.)

`cargo test` runs BOTH kinds, grouped in separate sections:
```
     Running unittests src/lib.rs      (unit)
     Running tests/integration.rs      (integration)
```
Filters: `--lib` (unit only), `--test <name>` (one integration file), `--bins`, etc.
`--lib` excludes integration tests — run plain `cargo test` to see both.

---

## Sticking points (my doubts -> corrections)

- **`cargo test --lib` hid the integration tests** — `--lib` = unit tests ONLY.
  Run plain `cargo test` for both sections.
- **Integration section didn't appear even without --lib** — because the UNIT tests
  were FAILING, cargo stopped before running the integration target. Keep tests
  green; a failing target can mask whether later ones even run.
- **"unit sees private because same CRATE"** — not quite. Same MODULE (inside the
  privacy boundary). Integration tests also depend on the same crate but are a
  SEPARATE crate outside the module tree, so they're still blocked. Module boundary
  is the deciding factor, not crate.
- **dead_code warning on a test-only helper** — a fn used only in tests still warns
  in the normal build (where it's unused). #[allow(dead_code)] or accept it.

---

## Tooling learned
```
cargo test                 # run ALL tests (unit + integration), grouped
cargo test -p <pkg>        # a specific package
cargo test --lib           # unit tests only (excludes integration)
cargo test --test <name>   # one integration file
cargo test <substr>        # only tests whose name contains <substr>
```
- error[E0603] = trying to use a private item (integration test touching non-pub).
- A failing test target can stop the run before later targets execute -> keep green.

---

## Reference (unverified this session - no live search)
- Book 11.1 How to Write Tests: https://doc.rust-lang.org/book/ch11-01-writing-tests.html
- Book 11.2 Running Tests: https://doc.rust-lang.org/book/ch11-02-running-tests.html
- Book 11.3 Test Organization: https://doc.rust-lang.org/book/ch11-03-test-organization.html
If any 404: start at https://doc.rust-lang.org/book/ and navigate to Ch. 11.

---

## 2-minute self-quiz
1. What does #[test] do? When does a test pass/fail?
2. What does #[cfg(test)] do, and why does it matter for the shipped binary?
3. Why assert_eq! over assert!(a == b)?
4. What does #[should_panic] test?
5. Unit vs integration: where does each live, and which sees private items? Why?
6. Why do integration tests need a lib.rs?
7. Does `cargo test` run both kinds? What does --lib do?
