# Rust daily katas (15–20 minutes, weekdays from 2027-01-04)

Purpose: keep Rust sharp while Go is the main language. Reference docs: [`rust-conversions.md`](rust-conversions.md) and [`rust-iterators.md`](rust-iterators.md).

**Schedule (scheduled tasks, set up 2027-01-01):** weekdays at **08:21** Berlin time the day's kata arrives (task, functions practised, one hint — no solution); at **20:43** a conditional reminder ("if you haven't done it yet…" — the task can't see whether it's done). Kata number = weekdays counted from Monday 2027-01-04 (kata 1) → kata 20 on 2027-01-29, then it cycles. Push notifications need the Claude app on a phone with notifications allowed; otherwise turn on email in each task's settings.

**How to do one:**
1. Solve it on play.rust-lang.org. Type it yourself.
2. Prefer one iterator chain where it reads well — then ask: would a `for` loop be clearer?
3. Paste the solution into the **Rust learning** project for review (idioms, simpler alternatives).
4. Stuck for more than 5 minutes → look up the listed methods in the reference docs.

| # | Kata | Practises |
|---|---|---|
| 1 | Parse `"12.5, 13.0, x, 14.2, -1"` into `Vec<f64>`: (a) lenient, skipping bad values → `[12.5, 13.0, 14.2, -1.0]`; (b) strict, `Result<Vec<f64>, _>` → `Err` | `split`, `trim`, `filter_map`, `parse`, `collect::<Result<…>>` |
| 2 | Hex EUI `"70b3d57ed0001234"` → `[u8; 8]`, and back to lowercase hex | `step_by`, `u8::from_str_radix`, `collect::<Result<Vec<_>,_>>`, `try_into`, `format!("{b:02x}")`, `collect::<String>()` |
| 3 | Readings `&[f64]`: min, max, average, count above a threshold | `max_by` + `total_cmp`, `sum`, `filter().count()` |
| 4 | Word frequencies of a sentence → top 3 words by count | `split_whitespace`, `entry().or_insert(0)`, `sort_by_key` + `Reverse`, `take(3)` |
| 5 | `Vec<(u32 sensor_id, f64 value)>` → `HashMap<u32, Vec<f64>>` | `fold` or a loop with `entry().or_default().push()` |
| 6 | Validation: all readings ≥ 0? any > 100? index of the first > 100? | `all`, `any`, `position` |
| 7 | Jumps: readings `[1.0, 2.0, 9.0, 9.5, 3.0]`; index pairs where the change > 5.0 → `(1,2)` and `(3,4)` | `windows(2)`, `enumerate`, `filter_map` |
| 8 | Run-length encode `"aaabcc"` → `"a3b1c2"` | `as_bytes().chunk_by`, `map`, `format!`, `collect::<String>()` |
| 9 | Config lookup in `HashMap<&str, &str>`: `"port"` as `u16`, default 3000, error if present but invalid | `get`, `map(parse)`, `transpose`, `unwrap_or` |
| 10 | Time-sorted readings: those before a cutoff, and the rest | `take_while`, `skip_while` (or `partition_point` on slices) |
| 11 | Nested `Vec<Site { sensors: Vec<Sensor { readings: Vec<f64> } }>`: total reading count, all sensor ids | `flat_map`, `map`, `sum`, `collect` |
| 12 | Split readings into valid/invalid; unzip `(id, value)` pairs into two Vecs | `partition`, `unzip` |
| 13 | Running totals `[1,2,3,4]` → `[1,3,6,10]`; then a running average | `scan` |
| 14 | CSV line from values, with `fold`, then with `map` + `join` — compare | `fold`, `join` |
| 15 | Safe conversions: `i64` limit → `usize`, `u32` → `u8` with a clear error, float average → rounded `i64` | `try_from`, `map_err`, `round() as i64` |
| 16 | Strings: reverse the words; palindrome ignoring case; count uppercase ASCII | `split_whitespace().rev()`, `chars().rev().eq(…)`, `to_lowercase`, `bytes().filter` |
| 17 | Unique sorted serial ids: (a) `sort_unstable` + `dedup`; (b) `HashSet` → `Vec` → sort | `sort_unstable`, `dedup`, `collect::<HashSet<_>>` |
| 18 | Implement `Iterator` for `Countdown(u32)`, then `Fibonacci`; use `.take(10).filter(…)` | `impl Iterator`, `type Item`, `next` |
| 19 | Tokenize `"12+34-5"` into numbers and operators, then evaluate | `chars().peekable()`, `peek`, `next_if` |
| 20 | `parse_line(&str) -> Result<Reading, ParseError>` with a custom error enum, `From<ParseIntError>` and `?`; parse many lines, collect the errors separately | `impl From`, `?`, `partition(Result::is_ok)` |

After 20: repeat the slow ones, or combine (e.g. 1 + 5 + 3: parse a log, group by sensor, stats per sensor).

## Log

| Date | # | Notes from review |
|---|---|---|
| | | |
