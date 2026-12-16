# logpipe

A **concurrent log/event processing pipeline** in Rust: ingest raw log lines from multiple sources, parse + filter them in a parallel worker stage, and aggregate the survivors into stats.

Think **`tail -f | grep | awk`, concurrent** — the core shape of a real observability pipeline (Vector, Fluent Bit) or a stream consumer (Kinesis).

Built on `crossbeam-channel`. Project B of a Rust concurrency series (after `threadpool`).

---

## The idea in one picture

```
sources ──► channel A ──► workers ──► channel B ──► aggregator
(produce    (fan-in)      (fan-out +   (fan-in)      (reduce to
 raw text)                parse/filter)               Summary)
```

**A pipeline is just stages linked by channels.** Every box is one or more threads; every arrow is a channel. The whole thing is built from one primitive — `producer → channel → consumer` — chained and widened.

---

## Full architecture

```
          Vec<Vec<String>>   (input — one Vec of raw lines per source)
                 │
                 ▼
 ┌──────────┐ ┌──────────┐ ┌──────────┐
 │ source 0 │ │ source 1 │ │ source N │      producer threads — emit raw String
 └────┬─────┘ └────┬─────┘ └────┬─────┘
      └ tx_a.clone ┴ tx_a.clone ┘            drop original tx_a after spawning
                   ▼
          ╔═══════════════════╗
          ║   channel A       ║  bounded(100)        ← FAN-IN
          ║   Sender<String>  ║
          ╚═════════╤═════════╝
      ┌──────┬──────┼──────┬──────┐          rx_a.clone() per worker (MPMC)
      ▼      ▼      ▼      ▼      ▼
      ┌─────┐┌─────┐┌─────┐┌─────┐             4 worker threads:
      │ w0  ││ w1  ││ w2  ││ w3  │               parse  (String → Option<Event>)
      └──┬──┘└──┬──┘└──┬──┘└──┬──┘               filter (drop INFO)
      └ tx_b.clone ┴ tx_b.clone ┘            drop original tx_b after spawning
                   ▼
        ╔════════════════════╗
        ║   channel B        ║  bounded(100)       ← FAN-IN again
        ║   Sender<Processed>║   Processed = Event | Malformed
        ╚═════════╤══════════╝
                  ▼
          ┌───────────────┐
          │   aggregate   │   main thread — reduce the stream
          └───────┬───────┘
                  ▼
      Summary { total, by_type, malformed }
                  │
      join(workers) → surface any panic
```

Three stages, two channels, three kinds of concurrency pattern stacked:

- **fan-in** — many producers → one channel (both channels)
- **fan-out** — one channel → many workers (channel A)
- **reduce** — many messages → one summary (the aggregator)

---

## The data on the wire

| Stage boundary | Type | Meaning |
|----------------|------|---------|
| sources → chan A | `String` | raw, unparsed log line |
| workers → chan B | `Processed` | a parsed `Event` **or** a `Malformed` marker |
| aggregator → caller | `Summary` | the rolled-up stats |

```rust
pub struct Event {
    pub source: String,       // "web-01"
    pub event_type: String,   // "ERROR"
    pub message: String,      // "disk full"
}

enum Processed {              // the worker's verdict on each line
    Event(Event),            //   parsed and kept
    Malformed,               //   couldn't parse
}

pub struct Summary {
    pub total: usize,                     // valid events kept  (== sum of by_type values)
    pub by_type: HashMap<String, usize>,  // "ERROR" -> 2, "WARN" -> 1
    pub malformed: usize,                 // lines that failed to parse
}
```

---

## How each line is processed — the three fates

Every raw line meets one of three ends:

```
raw line ──► parse_event ──┬─ None ──────────────────► Processed::Malformed ─► malformed += 1
                           │                               (couldn't parse)
                           │
                           └─ Some(event) ─┬─ "INFO" ──► dropped, nothing sent ─► (filtered)
                                           │
                                           └─ else ────► Processed::Event ─────► counted in by_type
```

- **Parsing is structural** — "can I pull `source` + `level` out of this line?" `parse_event` returns `None` if not.
- **Filtering is policy** — applied to a *valid* event: "do I care about `INFO`?" (No — dropped.)

Keeping these separate is deliberate: "we dropped 40% of lines **on purpose**" and "we **failed to parse** 40% of lines" are opposite signals, and the `Summary` reports them as different numbers.

---

## The channel mechanics (the interesting part)

### Fan-in — `Sender::clone`

Each source thread gets its own `tx_a.clone()`. A `Sender` is `Clone`; cloning just bumps a refcount on the **one shared channel** — a cheap handle, not a copy of the queue. All clones send into the same channel.

### Fan-out — `Receiver::clone`

Each worker gets its own `rx_a.clone()`. crossbeam's `Receiver` is `Clone` (MPMC), so the workers share channel A with **no `Arc<Mutex>`** — crossbeam hands each queued line to exactly one worker, lock-free.

### Shutdown — close by dropping senders

The pipeline shuts down by a **channel-close cascade**:

```
sources finish ─► all tx_a dropped ─► chan A disconnects
                                          │
                        workers' `for raw in rx_a` loops end
                                          │
                        workers drop their tx_b ─► chan B disconnects
                                          │
                        aggregate's loop ends ─► returns Summary
                                          │
                        join(workers) ─► surface any panic
```

Two rules make this work:

1. **A receive loop ends only when every sender is dropped.** So after cloning `tx_a` for the sources, you must `drop` the original — otherwise it lingers in `run` and the channel never disconnects → **deadlock**. Same for `tx_b` after the workers. **N channels → N sender-drops.**
2. **Senders keep a channel open; receivers don't.** A lingering *receiver* is inert — it adds no sender and blocks nothing. That's why the shutdown choreography only ever chases **senders** (`tx_a`, `tx_b`), never receivers.

### Backpressure — `bounded` channels

Both channels are `bounded(100)`. When a channel is full, `send` **blocks** (it still only errors on *disconnect*). This caps memory and makes the slowest stage set the pace. Crucially, backpressure flows **upstream**:

```
aggregator slow
  └─► chan B fills
        └─► workers block on send
              └─► workers stop draining chan A
                    └─► chan A fills
                          └─► sources block on send
                                └─► sources stop reading input
```

An **unbounded** channel here would be a memory leak waiting for a traffic spike — a fast source could outrun a slow aggregator and balloon memory without limit. (Python parallel: `queue.Queue(maxsize=n)` vs an unbounded queue.)

No deadlock risk: the pipeline is a straight line and the aggregator always drains, so blocking is always transient. (Bounded channels only deadlock with a *cycle* in the graph.)

### Graceful shutdown — join + panic surfacing

Workers' `JoinHandle`s are collected and `join`ed **after** the aggregator drains:

```rust
let summary = aggregate(rx_b);                  // 1. DRAIN first
for h in handles {
    h.join().expect("worker thread panicked");  // 2. THEN join
}
summary
```

- `join()` returns `Err` if a worker **panicked** — the only way a panic crosses back to the main thread. Without it, a panicked worker is swallowed and `run` returns a **silently short** `Summary`. `join` is **detection**, not prevention (the worker is already dead; join is how you *find out*).
- **Drain before join:** if you joined first, a full `bounded` chan B with nobody draining would block the workers on `send` → `join` hangs forever. The consumer must run first. (This is threadpool's "close the channel before you join," one stage down.)

> **`join` vs `catch_unwind`:** `join` (in `run`) *detects* a dead thread. `catch_unwind` (in the worker loop) would *prevent* one bad line from killing the worker — a different tool for a different job. logpipe uses `join` only.
>
> **Python anchor:** a raw `threading.Thread` that raises just dies (detached); `future.result()` **re-raises** the worker's exception in the caller — exactly `join().expect()`.

---

## Usage

```rust
use logpipe::run;

let summary = run(vec![
    vec![
        "web-01 ERROR disk full".to_string(),
        "db-02 INFO healthy".to_string(),     // filtered
    ],
    vec![
        "web-01 WARN high load".to_string(),
        "oops".to_string(),                   // malformed (one token)
        "cache-1 ERROR evicted".to_string(),
    ],
]);

// summary.total     == 3
// summary.by_type   == {"ERROR": 2, "WARN": 1}
// summary.malformed == 1
```

**Run the tests** (it's a library — no `main`, so it's tested, not `cargo run`):

```bash
cargo test -p logpipe
cargo test -p logpipe -- --nocapture   # show println! output
```

---

## Dependencies

```toml
[dependencies]
crossbeam-channel = "0.5"
```

---

## Roadmap

- ✅ **L1** pipeline skeleton · ✅ **L2** fan-in · ✅ **L3** worker stage (parse + filter)
- ✅ **L4a** real aggregation · ✅ **L4b** malformed handling + bounded backpressure · ✅ **L4c** graceful shutdown (join)
- ⏳ early/signaled shutdown (`select!` + stop channel) — streaming model, likely in `sensorhub`
- ⏳ per-line `catch_unwind` panic isolation
- ⏳ structured formats (JSON/logfmt), timestamps, windowed aggregation
- 🅿️ elastic worker scaling (parked)

## Known limitations

- **Batch model only** — runs until input is exhausted; no way to stop a long-running pipeline mid-stream yet.
- **`send(...).unwrap()` assumes the consumer never leaves early** — fine for batch; must become disconnect-handling once early shutdown exists.
- **No per-line panic isolation** — a worker panic is *detected* (join), not *survived* (catch_unwind).
- **Filtered lines aren't counted** (only kept + malformed are).
- **Fixed 4 workers, fixed bound of 100** — both are hard-coded tuning knobs.
- **Whitespace-delimited parsing only** — `source level message...`; no JSON/logfmt, no timestamps.

---

*Design rationale, every decision, and the questions behind them: see `logpipe-ADR.md`.*
