# Logpipe — Architecture Decision Record (ADR)

**Status:** Layers 1–4 complete (2026-12-14)
**Project:** Project B of the Rust concurrency series — built after `threadpool`, before `sensorhub`.
**What it is:** a concurrent log/event processing pipeline — ingest raw log lines from multiple sources, parse + filter them in a parallel worker stage, and aggregate the survivors into stats. Think `tail -f | grep | awk`, concurrent.

---

## How to read this ADR

Decisions are grouped by the **layer** that introduced them, in the order they were made. Each decision records:

- **Context** — the problem or question that prompted it
- **Decision** — what we chose
- **Why** — the reasoning
- **Consequences** — what it bought us, and what it cost

A decision superseded later carries a pointer to the one that replaced it. The **Final Architecture**, **Known Limitations**, and **Verification** sections at the end describe the end state after Layer 4.

The build was deliberately layered:

| Layer | Topic | Added |
|-------|-------|-------|
| L1 | Pipeline skeleton | one source → channel → aggregator |
| L2 | Fan-in | many sources → one channel |
| L3 | Worker stage | sources → chan A → N parse/filter workers → chan B → aggregator |
| L4a | Real aggregation | `HashMap` stats instead of a `Vec` sink |
| L4b-i | Malformed handling | `Processed` sum type; keep / filter / malformed |
| L4b-ii | Bounded backpressure | `bounded` channels; upstream propagation |
| L4c | Graceful shutdown | join handles + panic surfacing |

---

## The core mental model

**A pipeline is stages linked by channels.** Everything in logpipe is built from one primitive — `producer → channel → consumer` — chained and widened:

```
sources ──► channel A ──► workers ──► channel B ──► aggregator
(produce)   (fan-in)     (fan-out +   (fan-in)     (reduce)
                          parse/filter)
```

Each arrow is a channel; each box is one or more threads. Get one `producer → channel → consumer` link solid, and the rest is more of the same.

---

# Layer 1 — The pipeline skeleton

### D1 — crossbeam-channel over `std::sync::mpsc`
- **Context:** need a channel to connect stages; workers will later need to share a receiver.
- **Decision:** use `crossbeam-channel` (`unbounded` / `bounded`, `Sender`, `Receiver`).
- **Why:** crossbeam's `Receiver` is `Clone` (MPMC — multi-producer, multi-consumer), so multiple workers can share one receiver by cloning it — no `Arc<Mutex<Receiver>>`. `std::sync::mpsc` is single-consumer; `std::sync::mpmc` is still nightly-only. This reuses the exact decision from `threadpool` Layer 4.
- **Consequences:** lock-free dispatch, clonable both ends, `select!` available for later. One external dependency (`crossbeam-channel = "0.5"`).

### D2 — Single-file module layout (for now)
- **Context:** should the code be split into `source.rs`, `aggregator.rs`, `lib.rs`?
- **Decision:** keep everything in `lib.rs` until a module genuinely earns its own file.
- **Why:** Rust convention is "start in one file, split when it grows past ~100 lines or a module becomes an independent unit." Splitting three tiny functions adds `mod` + `pub` + `use` ceremony around code too small to navigate.
- **Python contrast:** in Python a file *is* a module automatically (`from source import source`). In Rust a file is invisible until a parent writes `mod source;` — that line is the wiring, and items are private to their module unless marked `pub`/`pub(crate)`.
- **Consequences:** simpler now; a planned split at the point modules get real (noted for future).

### D3 — Source runs on its own thread
- **Context:** where does the producer run?
- **Decision:** spawn `source` on its own thread; run the consumer (`aggregate`) on the calling thread.
- **Why:** the channel **decouples** producer and consumer — the source produces concurrently while the aggregator consumes, neither waiting on the other (up to buffering).
- **Consequences:** the blocking `aggregate` call *is* the wait — no explicit join needed at L1.

### D4 — Shutdown by channel close (drop the sender)
- **Context:** how does the consumer know when to stop?
- **Decision:** the consumer loops `for x in rx` until the channel disconnects; disconnect happens when the **sender is dropped**.
- **Why:** when `source` returns, its `tx` drops → the channel disconnects → crossbeam's receive-iterator drains any buffered items, then ends. Same signal as `threadpool`'s `recv() == Err` and `textstat`'s `rx.into_iter()`.
- **Consequences:** shutdown is implicit and clean — no sentinel value, no flag.

### D5 — `into_iter` (move), not `iter` (borrow), in the source
- **Context:** `source` owns `Vec<String>` and sends each line.
- **Decision:** `for line in lines` (consumes the Vec via `into_iter`), sending each `String` by value.
- **Why:** `lines.iter()` yields `&String`, forcing `line.to_string()` — a heap clone per line. Since `source` owns `lines` and never uses it again, hand the Strings over by value: zero clones.
- **Python contrast:** Python never distinguishes copy-vs-reference while iterating (everything is a GC'd reference). Rust forces the choice: `iter()` when you still need the collection, `into_iter()` when you're done with it.

---

# Layer 2 — Fan-in (many sources → one channel)

### D6 — Fan-in via `Sender::clone`
- **Context:** three source threads must all feed one channel, but `thread::spawn` takes a `move` closure (each wants to own its sender).
- **Decision:** give each thread its own `tx.clone()`.
- **Why:** a `Sender` is `Clone`; cloning bumps an internal refcount on the one shared channel — a cheap *handle*, not a copy of the queue. Every clone sends into the same channel. (Mirror of sharing the `Receiver` in `threadpool`.)

### D7 — Drop the original `tx` after spawning sources
- **Context:** with the sources cloning `tx`, the test hung forever.
- **Decision:** after the spawn loop, `drop(tx_a)` explicitly (we picked explicit drop over "hand the original to the last thread").
- **Why — the deadlock in slow motion:** the aggregator's loop ends only when **all** senders are dropped. If the original `tx` lingers in `run`'s scope, the channel never fully disconnects → `for _ in rx` blocks forever. And the original can't drop until `run` returns, which can't happen until `aggregate` returns, which needs the channel disconnected → circular wait.
- **Consequences:** one explicit `drop` per channel, right after its producers are spawned. This is the flip-side of D4.

### D8 — Senders keep a channel open; receivers don't
- **Context:** do we also need to drop leftover receivers?
- **Decision:** no — dropping lingering **receivers** is optional (tidiness only). Only **senders** need chasing.
- **Why:** a channel disconnects for receivers when the last **sender** drops. A lingering receiver adds no sender, consumes nothing, and never blocks shutdown. This is *the* asymmetry that makes the whole shutdown choreography only ever drop senders (`tx_a`, `tx_b`), never receivers.

### D9 — Assert counts, not order (concurrency test discipline)
- **Context:** fan-in merges three producers; what can a test assert?
- **Decision:** assert the **total count**, never the sequence.
- **Why:** with fan-in the arrival order is non-deterministic — the threads interleave however the scheduler runs them. Asserting a sequence tests the scheduler, not your code; asserting a count is order-independent and stable.
- **Python contrast:** same reason `concurrent.futures` results come back in completion order unless you use `map` — merging concurrent producers never preserves input order for free.

---

# Layer 3 — The worker stage (the real pipeline)

### D10 — Raw `String` stage 1→2; parsed `Event` stage 2→3
- **Context:** the flowing type changes once parsing enters.
- **Decision:** channel A carries raw `String`; channel B carries structured `Event { source, event_type, message }`.
- **Why:** sources are *dumb* — they emit raw text (like `tail -f`). Structure is produced by the worker stage, downstream. The type on the wire tells you which stage you're between.

### D11 — Parsing lives in the worker, not the source
- **Context:** an early draft pre-parsed events before `source` (made `source` take `Vec<Event>`).
- **Decision:** sources emit raw `String`; the **worker** parses.
- **Why:** the entire reason the worker stage exists is to **parallelize** the CPU work of parsing/filtering across N threads (fan-out). Pre-parsing before the pipeline does that work serially, outside the thing built to parallelize it.

### D12 — Fan-out via `Receiver::clone` (no `Arc<Mutex>`)
- **Context:** N workers must share channel A.
- **Decision:** each worker gets `rx_a.clone()`.
- **Why:** crossbeam's `Receiver` is `Clone` (MPMC) — the N workers each own a clone of the same receiving end; crossbeam hands each queued item to exactly one worker, lock-free. Exactly `threadpool` Layer 4 — the Mutex that Layer 1 of threadpool needed is gone.

### D13 — Two channels ⇒ two shutdown edges
- **Context:** with a middle stage there are now two channels to close.
- **Decision:** `drop(tx_a)` after the sources; `drop(tx_b)` after the workers.
- **Why — shutdown propagates down the pipeline:** sources finish → all `tx_a` dropped → chan A disconnects → workers' `for raw in rx_a` loops end → workers drop their `tx_b` clones → chan B disconnects → `aggregate` ends. Miss **either** drop and the pipeline hangs. The rule: **N channels → N sender-drops.**

### D14 — `parse_event -> Option<Event>`; `?` handles "not enough tokens"
- **Context:** a line may be malformed (too few tokens).
- **Decision:** parse with `split_whitespace()` + `.next()?` for each required field.
- **Why:** `split_whitespace()` returns a lazy iterator; `.next()` advances it and returns `Option<&str>`. `.next()?` unwraps the token or short-circuits the whole function to `None`. This is Python's `source, level, *rest = line.split()` — except Rust's `?` turns "not enough values to unpack" into a tidy `None` instead of a `ValueError` crash.
- **Note:** the iterator has memory — after two `.next()` calls it's positioned at the 3rd token, so `parts.collect::<Vec<_>>().join(" ")` grabs exactly the message remainder.

### D15 — (L3 interim) Filter folded into parse via `Option`
- **Context:** early L3 filtered `INFO` inside `parse_event` by returning `None`.
- **Decision (interim):** `None` meant "drop" (filtered or unparseable).
- **Superseded by D19** — conflating "filtered on purpose" with "couldn't parse" is a real defect; L4b-i split them.

---

# Layer 4a — Real aggregation (stats, not a sink)

### D16 — `Summary { total, by_type }`; aggregation is reduction, not retention
- **Context:** `aggregate` was piling every `Event` into a `Vec`.
- **Decision:** `aggregate` returns a `Summary` with `total: usize` and `by_type: HashMap<String, usize>` — counts by level. **No retained event list.**
- **Why:** a log pipeline exists to **roll a stream up** (`awk '{print $2}' | sort | uniq -c`). Keeping every event is the unbounded memory growth that backpressure later exists to prevent. The aggregator *reduces*.

### D17 — `HashMap` entry API for counting
- **Context:** increment a per-level counter.
- **Decision:** `*by_type.entry(event.event_type).or_insert(0) += 1;`
- **Why:** `entry(key)` finds the slot (taking **ownership** of the `String` key — no clone, since we own `event`), `.or_insert(0)` returns a `&mut usize` (inserting `0` if the key is new), `*… += 1` increments through the mutable reference. **One hash lookup, not two.**
- **Python contrast:** `defaultdict(int)` / `counts[level] = counts.get(level, 0) + 1`, made explicit — Rust hands you a `&mut` straight into the map's slot.

### D18 — Move-out of a struct field (partial move)
- **Context:** an early draft did `event_list.push(event)` then read `event.event_type` → `E0382: use of moved value`.
- **Decision:** don't retain the event; move just `event.event_type` into the map key.
- **Why:** `push(event)` transfers ownership of the whole event into the Vec — the binding is dead afterward. Moving *one field* you're done with (a partial move) is fine because `event` is never touched again.
- **Python contrast:** `list.append(event)` keeps a reference, so `event.event_type` still reads afterward. Rust's `push` transfers ownership — there's no lingering handle.

---

# Layer 4b-i — Honest malformed handling

### D19 — Separate parsing (structural) from filtering (policy)
- **Context:** `parse_event` returned `None` for two different things — a deliberately filtered `INFO` line, and an unparseable line. "We dropped 40% on purpose" and "we failed to parse 40%" are opposite signals.
- **Decision:** `parse_event` returns `None` **only** for structurally unparseable lines. The `INFO` filter moves into the worker, applied to a *valid* parsed event.
- **Why:** parsing is structural ("can I extract source + level?"); filtering is policy ("do I care about this valid event?"). Conflating them hides the parse-error rate — a data-quality signal.

### D20 — `Processed` sum type as the channel-B message
- **Context:** the worker now has two kinds of thing to report downstream.
- **Decision:**
```rust
enum Processed {
    Event(Event),
    Malformed,
}
```
- **Why:** enums as **channel message types** — same idea as `threadpool`'s `Task` struct, but a *sum* type (one-of) rather than a *product* type (all-of). The aggregator `match`es on it.

### D21 — Three outcomes, explicitly
- **Context:** every raw line has one of three fates.
- **Decision:**

```
raw ──► parse_event ──┬─ None ─────────────────► Processed::Malformed  → malformed += 1
                      │
                      └─ Some(event) ─┬─ "INFO" ─► dropped (filtered, nothing sent)
                                      │
                                      └─ else ───► Processed::Event    → counted in by_type
```

- **Why:** keep / filter / malformed are genuinely different; a robust pipeline counts the ones that matter (kept, malformed) and silently discards the ones it's told to (filtered).

### D22 — Count `total` in the `Event` arm (invariant)
- **Context:** a draft put `total += 1` *outside* the `match`, so it counted malformed messages too.
- **Decision:** increment `total` **inside** the `Processed::Event` arm, next to the `by_type` bump.
- **Why:** `total` means "valid events kept," and must satisfy the invariant `total == sum(by_type.values())`. Counting outside the match breaks that invariant the moment a malformed line appears.

---

# Layer 4b-ii — Bounded backpressure

### D23 — `bounded(n)` channels instead of `unbounded()`
- **Context:** an unbounded channel grows without limit if a downstream stage lags.
- **Decision:** `bounded(100)` on both channels.
- **Why:** a ceiling per channel caps memory. `send` **blocks** when the channel is full (it still only returns `Err` on **disconnect** — the `block(send)` vs `reject(try_send)` distinction from `threadpool`). So `tx.send(...).unwrap()` stays correct.
- **Python contrast:** `queue.Queue(maxsize=n)` / `asyncio.Queue(maxsize=n)` — `put()` blocks when full. An unbounded queue under sustained load is the classic memory-leak-under-backpressure footgun.

### D24 — Backpressure propagates **upstream**
- **Context:** what actually happens when the aggregator is slow?
- **Decision / insight:**

```
aggregator slow
  └─► chan B fills (100)
        └─► workers block on tx_b.send()
              └─► workers stop draining chan A
                    └─► chan A fills (100)
                          └─► sources block on tx_a.send()
                                └─► sources stop reading input
```

The **slowest stage sets the pace** for the whole pipeline, and total memory is capped at roughly `capA + capB + in-flight`. This is the pipeline generalization of threadpool's bounded queue — now the throttle **cascades** across stages.

### D25 — No deadlock risk (acyclic pipeline + always-draining consumer)
- **Context:** bounded channels *can* deadlock.
- **Decision / reassurance:** safe here.
- **Why:** bounded-channel deadlock requires a **cycle** in the pipeline graph. Logpipe is a straight line (source → workers → aggregator) and the aggregator *always* drains chan B, so blocking is always transient and resolves. Acyclic + a consumer that always consumes = no deadlock.

---

# Layer 4c — Graceful shutdown (join + panic surfacing)

### D26 — Collect worker handles and `join` them
- **Context:** `thread::spawn` handles were being discarded (threads detached). If a worker **panics**, the panic unwinds only its own thread, the drop cascade still completes, and `run` returns a **silently short** `Summary` — your code never learns a worker died.
- **Decision:** keep the `JoinHandle`s; after `aggregate`, `join` each and surface panics:
```rust
for h in handles {
    h.join().expect("worker thread panicked");
}
```
- **Why:** `join()` returns `Result` — `Ok(())` if the thread finished, `Err(payload)` if it **panicked**. That `Err` is the *only* way a panic crosses back to the main thread (a panic can't jump threads on its own). `.expect()` re-raises it loudly instead of returning a wrong-looking `Summary`.
- **Key distinction — detection, not prevention:** `join` does **not** protect the worker or recover lost work; the worker is already dead. `join` is how `run` *notices*.

### D27 — Drain **before** join (ordering)
- **Context:** could we join before `aggregate`?
- **Decision:** `aggregate` (drain) **first**, then `join`.
- **Why:** with `bounded` channels, if nobody drains chan B (because we're sitting in `join()`), workers **block on `tx_b.send()`** → never finish → `join()` waits forever → deadlock. The consumer must run first to keep the channel draining; once `aggregate` returns, chan B is disconnected (every worker already exited or panicked), so each `join()` returns immediately. This is `threadpool`'s "close the channel before you join," pipeline edition.

### D28 — `join` (detection) vs `catch_unwind` (prevention)
- **Context:** what if we want a worker to *survive* a bad line?
- **Decision / clarification:** two different tools, two different jobs.

| Goal | Tool | Where |
|------|------|-------|
| Find out a thread died (after the fact) | `join()` → check `Err` | in `run` |
| Prevent one bad line from killing the worker | `catch_unwind(AssertUnwindSafe(...))` | in `worker`'s loop |

- **Why:** `join` reports on threads that didn't make it. `catch_unwind` (from `threadpool` Layer 3) keeps the thread alive by isolating the panic per item. Logpipe currently uses only `join` (detection); `catch_unwind` is a future option if worker logic grows panic-prone.
- **Python anchor:** a raw `threading.Thread` that raises just dies (detached); `future.result()` **re-raises** the worker's exception in the calling thread — exactly `join().expect()`.

---

## Testing decisions

### D29 — A test must exercise the path it claims to test
- **Context:** the first malformed test asserted `malformed == 0` on input with **no** malformed line — so the entire malformed path (enum variant, worker `None` arm, aggregator counter) was never driven. It proved nothing about the new feature.
- **Decision:** every test drives the path it asserts: feed a genuinely malformed line (`"oops"`) and assert `malformed == 1`, feed `INFO` lines and assert they're absent from `by_type`, etc.
- **Why:** a test that doesn't drive the new path gives false confidence. Combined with D9 (count, not order), this is the concurrency-testing discipline for logpipe.

### D30 — `#[should_panic]` for panic behavior; test the mechanism in isolation
- **Context:** how to test that `join` surfaces a worker panic, when logpipe has no panic path?
- **Decision:** test the **mechanism** standalone — spawn a panicking thread, assert `join().is_err()`. For integrated panic tests, `#[should_panic(expected = "...")]` catches `run` re-raising via `.expect()`.
- **Why:** `#[should_panic]` only catches the panic *because* of the `join().expect()` in `run` — a detached worker's panic would never reach the test thread. So the panic test also validates that the join wiring does its job. Injecting a test-only panic sentinel into production is a smell; dependency-injecting the transform is the clean fix if ever needed.

---

## Final architecture (end of Layer 4)

```
       Vec<Vec<String>>  (input: one Vec per source)
                    │
                    ▼
┌──────────┐   ┌──────────┐   ┌──────────┐
│ source 0 │   │ source 1 │   │ source N │     producer threads — emit raw String
└────┬─────┘   └────┬─────┘   └────┬─────┘
     └─ tx_a.clone  ┴   tx_a.clone ┘          (drop original tx_a after spawning)
                    ▼
          ╔═══════════════════╗
          ║   channel A       ║  bounded(100)   ← fan-in
          ║   Sender<String>  ║
          ╚═════════╤═════════╝
      ┌──────┬──────┼──────┬──────┐           rx_a.clone() per worker (MPMC)
      ▼      ▼      ▼      ▼      ▼
       ┌─────┐┌─────┐┌─────┐┌─────┐            4 worker threads:
       │ w0  ││ w1  ││ w2  ││ w3  │              parse_event (String→Option<Event>)
       └──┬──┘└──┬──┘└──┬──┘└──┬──┘              + filter (drop INFO)
        └ tx_b.clone ┴ tx_b.clone ┘            (drop original tx_b after spawning)
                     ▼
          ╔════════════════════╗
          ║   channel B        ║  bounded(100)   ← fan-in
          ║   Sender<Processed>║   Processed = Event | Malformed
          ╚═════════╤══════════╝
                    ▼
            ┌───────────────┐
            │   aggregate   │   main thread — reduce to Summary
            └───────┬───────┘
                    ▼
            Summary { total, by_type: HashMap, malformed }
                    │
            join(worker handles) → surface any panic
```

**Reference implementation (`src/lib.rs`):**

```rust
use crossbeam_channel::{bounded, Receiver, Sender};
use std::collections::HashMap;
use std::thread::{self, JoinHandle};

#[derive(Debug)]
pub struct Event {
    pub source: String,
    pub event_type: String,
    pub message: String,
}

#[derive(Debug)]
pub struct Summary {
    pub total: usize,                     // valid events kept  (== sum of by_type values)
    pub by_type: HashMap<String, usize>,  // "ERROR" -> 2, "WARN" -> 1
    pub malformed: usize,                 // lines that couldn't be parsed
}

enum Processed {
    Event(Event),
    Malformed,
}

fn source(lines: Vec<String>, tx: Sender<String>) {
    for line in lines {
        tx.send(line).unwrap();
    }
}

fn worker(rx_a: Receiver<String>, tx_b: Sender<Processed>) {
    for raw in rx_a {
        match parse_event(raw) {
            Some(event) => {
                if event.event_type != "INFO" {        // filter: policy on a valid event
                    tx_b.send(Processed::Event(event)).unwrap();
                }
            }
            None => tx_b.send(Processed::Malformed).unwrap(),
        }
    }
}

fn parse_event(raw_event: String) -> Option<Event> {
    let mut parts = raw_event.split_whitespace();
    let source = parts.next()?;                          // None here = malformed
    let level = parts.next()?;
    let message = parts.collect::<Vec<_>>().join(" ");   // iterator already past tokens 1&2
    Some(Event {
        source: source.to_string(),
        event_type: level.to_string(),
        message,
    })
}

fn aggregate(rx_b: Receiver<Processed>) -> Summary {
    let mut by_type: HashMap<String, usize> = HashMap::new();
    let mut total = 0;
    let mut malformed = 0;
    for msg in rx_b {
        match msg {
            Processed::Event(data) => {
                *by_type.entry(data.event_type).or_insert(0) += 1;
                total += 1;                              // counted here → invariant holds
            }
            Processed::Malformed => malformed += 1,
        }
    }
    Summary { total, by_type, malformed }
}

pub fn run(sources: Vec<Vec<String>>) -> Summary {
    let (tx_a, rx_a) = bounded(100);                     // stage 1 → 2
    let (tx_b, rx_b) = bounded(100);                     // stage 2 → 3

    for lines in sources {
        let tx_a = tx_a.clone();
        thread::spawn(move || source(lines, tx_a));
    }
    drop(tx_a);                                          // shutdown edge #1

    let mut handles: Vec<JoinHandle<()>> = Vec::new();
    for _ in 0..4 {
        let rx_a = rx_a.clone();
        let tx_b = tx_b.clone();
        handles.push(thread::spawn(move || worker(rx_a, tx_b)));
    }
    drop(rx_a);                                          // optional (receiver — inert)
    drop(tx_b);                                          // shutdown edge #2

    let summary = aggregate(rx_b);                       // drain FIRST

    for h in handles {                                   // THEN join → surface panics
        h.join().expect("worker thread panicked");
    }

    summary
}
```

---

## Known limitations (end of Layer 4)

- **No early/signaled shutdown.** The pipeline is a **batch** model: it runs until the input Vecs are exhausted. There is no way to tell a long-running pipeline to stop and drain mid-stream. That needs long-running sources + a stop signal (`select!` + a shutdown channel) — deferred, and a more natural fit for `sensorhub` (streaming telemetry).
- **`send(...).unwrap()` assumes the consumer never disappears early.** True in the batch model. The moment an early-stop signal exists, a consumer quitting mid-stream makes `send` return `Err` → `unwrap` panics the producer. Graceful early shutdown must replace these unwraps with disconnect handling.
- **No per-line panic isolation.** Workers use `join` (detection) but not `catch_unwind` (prevention). A panic in worker logic kills that worker (the others continue); it's surfaced by `join`, not survived. Add `catch_unwind` if worker logic grows panic-prone.
- **Filtered lines aren't counted.** `INFO` lines are silently discarded; only kept and malformed are tallied. Trivial to add a `filtered` counter if the drop rate becomes interesting.
- **Fixed worker count (4) and fixed bound (100).** Both are tuning knobs, hard-coded. Elastic worker scaling is explicitly parked (the same "Layer 5" idea as threadpool).
- **Parsing assumes whitespace-delimited `source level message...`.** No structured formats (JSON, logfmt), no timestamps.

---

## Verification

Unit tests in `src/lib.rs` (`cargo test -p logpipe`):

- **`filters_info_and_parses`** — feeds a mix of `ERROR`/`WARN`/`INFO` and one malformed line; asserts `total == 3` (kept), `by_type["ERROR"] == 2`, `malformed == 1`. Drives all three outcomes (D21, D29).
- **`join_turns_a_panic_into_err`** — spawns a panicking thread, asserts `join().is_err()`; validates the detection mechanism (D26) in isolation.

Test discipline: assert **counts, not order** (D9); every test **drives the path it asserts** (D29).

Run a library's tests with `cargo test -p logpipe` — a library has no `main`, so it is tested or consumed, never `cargo run`.

---

## Roadmap

| Status | Item |
|--------|------|
| ✅ L1 | Pipeline skeleton (source → channel → aggregator) |
| ✅ L2 | Fan-in (many sources → one channel) |
| ✅ L3 | Worker stage (parse + filter), two channels, fan-out |
| ✅ L4a | Real aggregation (`HashMap` stats) |
| ✅ L4b-i | Malformed handling (`Processed` sum type) |
| ✅ L4b-ii | Bounded backpressure (upstream propagation) |
| ✅ L4c | Graceful shutdown (join + panic surfacing) |
| ⏳ future | Early/signaled shutdown (`select!` + stop channel) — likely in `sensorhub` |
| ⏳ future | Per-line `catch_unwind` panic isolation |
| ⏳ future | Structured formats (JSON/logfmt), timestamps, windowed aggregation |
| 🅿️ parked | Elastic worker scaling (shared with threadpool "Layer 5") |

**Production reference to study after logpipe:** Vector (Datadog's Rust observability pipeline — sources → transforms → sinks).
