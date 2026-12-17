# Sensorhub — Architecture Decision Record (ADR)

**Status:** Layers 1–4 complete (2026-12-17)
**Project:** Project C of the Rust concurrency series — built after `threadpool` and `logpipe`. The first **async** project.
**What it is:** an **async telemetry aggregator** on tokio. Many sensors stream readings concurrently; one aggregator merges them, emits per-window statistics (tumbling windows), and shuts down gracefully on Ctrl-C, draining in-flight data.
**Real-world analog:** a scaled-down **MQTT → Kinesis ingestion service** — the kind of data-plane infra software that sits between field devices and a stream, written in async Rust precisely because it juggles many I/O-bound connections.

---

## How to read this ADR

Decisions are grouped by the **layer** that introduced them. Each records **Context / Decision / Why / Consequences** (with a Python or threads contrast where it helps — this is a Python→Rust learner's project, and the whole point of sensorhub was to meet async *after* having built the thread-based versions in `threadpool`/`logpipe`).

A **Deep Async Concepts** appendix at the end captures the mechanics we dug into (polling vs events, `Pin`, fresh-vs-reused futures, spawn-vs-await) — the understanding behind the decisions.

The build was layered:

| Layer | Topic | Added |
|-------|-------|-------|
| L1 | Async foundations | tokio runtime, `async`/`.await`, `tokio::spawn` — two concurrent sensors |
| L2 | Async fan-in | many sensors → `tokio::sync::mpsc` → aggregator; named-fn refactor; graceful join |
| L3 | `select!` + windows | multiplex readings + timer; tumbling-window stats |
| L4 | Graceful shutdown | consumer-side drain with `rx.close()`, Ctrl-C in `main`, `watch` signal |

---

## The central decision: why async at all?

The reason sensorhub is async and `threadpool`/`logpipe` were threads:

- **Threads parallelize *work*. Async multiplexes *waiting*.**
- **CPU-bound** work (parsing, hashing, crunching) → **threads** (real parallelism across cores).
- **I/O-bound work with many concurrent tasks** (thousands of mostly-idle sensor/network connections) → **async** (cheap tasks parked on `.await`; threads would waste GBs sitting idle).

Telemetry ingestion is the canonical async case: many connections, each mostly waiting on I/O. 1000 OS threads = gigabytes of stack + scheduler thrash; 1000 async tasks = nearly free. Having built the *thread* version of a pipeline in `logpipe`, sensorhub is the *async* version — the comparison is the real lesson.

---

# Layer 1 — Async foundations

### D1 — Build on the tokio runtime (`#[tokio::main]`)

- **Context:** async Rust needs an executor to drive futures.
- **Decision:** use tokio; annotate `main` with `#[tokio::main]`.
- **Why:** Rust has **no built-in async runtime** (unlike Go, where it's baked into the language). `#[tokio::main]` sets up the runtime and runs `async fn main` on it. `tokio = { version = "1", features = ["full"] }` while learning; trim to `rt-multi-thread, macros, time, sync` for a real build.
- **Consequences:** one dependency; a binary crate (so we can `cargo run` and watch it stream).

### D2 — `async fn` returns a lazy `Future`; `.await` is the yield point

- **Context:** understanding what async actually does.
- **Decision / model:** calling an `async fn` runs nothing — it returns a `Future` (a lazy state machine). The body runs only when the future is `.await`ed or spawned. `.await` means "run this; while it waits on I/O/timer, hand the thread to another task; resume me when ready."
- **Why:** `.await` is the **only** place a task yields — async is **cooperative**, not preemptive. Between awaits a task runs uninterrupted. (A task that never awaits — e.g. a tight CPU loop or a blocking call — hogs its thread and starves others.)
- **Python contrast:** identical to `async def` returning a coroutine that doesn't run until awaited; `await` only legal inside `async def`; async-ness spreads up the call chain. Only functions that actually `.await` need `async` — pure helpers stay plain `fn`.

### D3 — `tokio::spawn` (tasks), not `thread::spawn` (OS threads)

- **Context:** running sensors concurrently.
- **Decision:** `tokio::spawn(sensor(...))` launches a lightweight **task** on the runtime.
- **Why:** a task is a ~KB state machine scheduled cooperatively by tokio across a few OS threads — not a ~MB OS thread scheduled preemptively by the kernel. Thousands of tasks are cheap.
- **Mapping to what we knew:** `thread::spawn → tokio::spawn`, `handle.join() → handle.await`, `thread::sleep() (blocks) → tokio::time::sleep().await (yields)`, "OS schedules threads → tokio schedules tasks".

---

# Layer 2 — Async fan-in

### D4 — `tokio::sync::mpsc` for the fan-in channel

- **Context:** many sensors feed one aggregator.
- **Decision:** `mpsc::channel::<Reading>(100)` — async, **bounded**, **multi-producer single-consumer**.
- **Why:** `tx.send(v).await` is async and **backpressure is built in** (it `.await`s when the buffer is full — no opt-in like crossbeam's `bounded`). `rx.recv().await` returns `Option<T>` — `Some` until closed, then **`None`**.
- **Contrast with crossbeam (logpipe):** tokio's `Receiver` is **not** `Clone` (single-consumer), unlike crossbeam's MPMC `Receiver`. Perfect for fan-in (many→one); a fan-out worker stage would need a different tool.

### D5 — Fan-in via `Sender::clone` + drop the original

- **Context:** each sensor task needs its own sender; the aggregator must learn when they're all done.
- **Decision:** clone `tx` per sensor; `drop(tx)` the original after spawning.
- **Why:** `rx.recv()` returns `None` only when **all** senders are dropped. A lingering original `tx` would keep the channel open forever — the same drop-the-original lesson as `logpipe`, with the async twist that the signal is `None` (not a disconnect `Err`).
- **Key nuance:** `None` means "all producers gone," **not** "no data right now." A quiet-but-alive sensor leaves `recv` **parked**, not returning `None`.

### D6 — Named `async fn`s over inline `async move` blocks

- **Context:** sensor/aggregator task bodies.
- **Decision:** extract `sensor` and `aggregate` into named `async fn`s; reserve inline `async move {}` for trivial glue.
- **Why:** **testability** (a named `async fn` can be driven by `#[tokio::test]`; an inline block can't), readability (`main` becomes a wiring diagram), and named frames in stack traces. Spawning a named fn also needs no `async move` ceremony — its params are already owned by the returned future.
- **Python contrast:** `def` vs `lambda` — reach for the named form when it's reused, non-trivial, or tested.

### D7 — Graceful join: collect handles, drain, then join

- **Context:** detached tasks swallow panics.
- **Decision:** collect sensor `JoinHandle`s; after the aggregator finishes, `handle.await` each.
- **Why:** **dropping a tokio `JoinHandle` detaches the task — it does not cancel it** (surprising if you come from structured-concurrency runtimes). `handle.await` returns `Result<T, JoinError>` — `Err` if the task panicked — so joining **surfaces** a dead sensor instead of silently losing its data. The async echo of `logpipe`'s L4c join.
- **Python anchor:** a raw `threading.Thread` that raises just dies (detached); `future.result()` re-raises — exactly `handle.await` returning `Err`.

---

# Layer 3 — `select!` + windowed stats

### D8 — `tokio::select!` to multiplex readings and a timer

- **Context:** the aggregator must handle two independent event sources at once — the next reading, and a periodic window tick.
- **Decision:** a `loop { tokio::select! { … } }` with a `recv` branch and an `interval.tick()` branch.
- **Why:** `select!` waits on all branches and runs whichever is ready first. It can't be done by "wait for a reading" (misses the timer) or "wait for the timer" (ignores readings). This is the crossbeam `select!` + `after()` idle-timer from `threadpool`, async edition.
- **Fairness:** if several branches are ready, `select!` picks one at random — so a flood of readings never starves the timer.

### D9 — `tokio::time::interval` for tumbling windows

- **Context:** emit stats every N seconds and reset.
- **Decision:** `interval(Duration::from_secs(1))`; on each `tick()`, emit the window (count + average) then zero the counters.
- **Why:** a telemetry aggregator rolls a stream into periodic summaries (`awk | sort | uniq -c`), not a per-reading log or one grand total. **Tumbling** = back-to-back non-overlapping buckets; resetting each tick makes each window independent.
- **Gotcha:** `interval`'s **first `tick()` fires immediately**, so the first window prints `0 readings` before data arrives — expected.
- **Quiet-period behavior:** the timer fires on its own clock regardless of data, so a silent stretch emits empty windows. That's a design choice, not a bug — for a sensor network, a window going quiet can itself be the **most important alert** (sensors went dark). Suppress empties with `if count > 0` only if silence is uninteresting.

### D10 — Single-consumer reduce (the map-reduce shape)

- **Context:** could the aggregator fall behind under load?
- **Decision:** keep a single aggregator (single-consumer); it processes readings serially.
- **Why:** aggregation combines into one running state (the tally), which wants **one owner** — N parallel counters would then need merging. Parallelism belongs **before** the reduce (many producers), not in it. This is map-reduce: parallel *map* (sensors), single *reduce* (aggregator). For trivial per-item work (counting), one consumer is plenty.
- **When to change it:** if per-reading work were *expensive*, one consumer would bottleneck → fan out to N worker tasks (logpipe's worker stage). The constraint is consumer *speed* vs arrival *rate*; backpressure (D11) guarantees nothing is lost in the meantime.

### D11 — Bounded channel = backpressure (burst absorption)

- **Context:** what if 1000 sensors fire at once into a `bounded(100)` channel?
- **Decision / insight:** the first 100 sends fill the buffer; the other ~900 tasks **block on `send().await`** (parked, waiting for a slot). The aggregator drains one at a time, each `recv` freeing a slot that wakes one blocked sender.
- **Why it's safe:** no data lost (overflow held as parked senders, not dropped), memory capped at ~buffer size (not "however fast producers can go"). An **unbounded** channel would instead spike memory under a burst. All 1000 land in the same window because the drain clears them before the next tick.

---

# Layer 4 — Graceful shutdown (consumer-side)

### D12 — Shutdown is the consumer's job; don't signal the producers

- **Context:** the initial design signaled the sensors to stop. But real sensors are **external physical devices** (MQTT publishers) you don't control.
- **Decision:** don't signal producers. Graceful shutdown lives entirely on **your** service: stop accepting new work, drain what's in flight, emit a final window, exit — without throwing errors. The source (broker/stream) retains whatever comes next for the next instance.
- **Why:** modelling the sensors as controllable was a toy artifact. The production shape is consumer-side drain. (This decision came directly from reasoning about the Dryad MQTT→Kinesis topology.)

### D13 — `rx.close()` — the drain primitive

- **Context:** how to "stop intake but finish the buffer" without producer cooperation?
- **Decision:** on shutdown, call `rx.close()`.
- **Why:** `Receiver::close()` closes the channel from the receiver side — **new sends are rejected** (`send` returns `Err`), **but already-buffered readings still drain** (`recv` returns the remaining `Some`s, then `None`). "Stop the intake, finish the pipe, then signal done" in one call. The aggregator's existing `None` branch then emits the final window and breaks — no new shutdown logic needed in the hot path.

### D14 — Graceful send: `is_err() → break`, not `.unwrap()`

- **Context:** after `rx.close()`, sensors' sends start failing.
- **Decision:** `if tx.send(...).await.is_err() { break; }` instead of `.unwrap()`.
- **Why:** once intake is closed, a sensor's attempt to send **new** data returns `Err` — `.unwrap()` would **panic** every sensor. `is_err() → break` stops the sensor cleanly. In the real system that `Err` is the device's publish refused at your boundary; the broker holds it for the next instance. This is "handle future data without throwing."

### D15 — Handle Ctrl-C in `main`, signal the aggregator via `watch`

- **Context:** where does the Ctrl-C listener live?
- **Decision:** `main` awaits `tokio::signal::ctrl_c()` **once** (no loop), then `watch::Sender::send(true)` tells the aggregator to `rx.close()`. The aggregator's `select!` gets a `shutdown.changed()` branch.
- **Why:** a one-shot event handled **once at the top level** needs no `pin!` and no fire-once guard. The aggregator's `shutdown.changed()` is a **fresh future each iteration** (like `recv()`, auto-pinned by the macro) and fires exactly once (it marks the value seen, then stays `Pending`) — so the hot loop stays clean. Shutdown *orchestration belongs in `main`*, not buried in the aggregator loop.
- **Rejected alternative:** putting a pinned `tokio::signal::ctrl_c()` directly in the aggregator's `select!` loop. It works but forces `tokio::pin!` + an `if !draining` guard (because a one-shot future must not be re-polled on the drain iterations) — ceremony that signals the signal is in the wrong place. See the appendix.

### D16 — `spawn` the aggregator (run it concurrently with the Ctrl-C wait)

- **Context:** `main` must run the aggregator *and* wait for Ctrl-C simultaneously.
- **Decision:** `let agg = tokio::spawn(aggregate(...));` then `ctrl_c().await`, then signal, then `agg.await`.
- **Why:** an inline `aggregate(...).await` would park `main` inside the aggregator's loop forever — it would never reach `ctrl_c().await`. `spawn` runs the aggregator in the background and returns a handle immediately, so `main` can wait on Ctrl-C concurrently. (In L2, with no concurrent wait, inline `.await` was correct — moving Ctrl-C into `main` is what forces the spawn.)
- **Rule of thumb:** await **inline** when the caller has nothing else to do; **spawn** when it must keep doing something else meanwhile.

---

## Shutdown choreography (end state)

```
sensors stream forever → aggregator emits a window every 1s
        │
   Ctrl-C pressed
        │
main: ctrl_c().await returns → shutdown_tx.send(true)
        │
aggregator: shutdown.changed() fires → rx.close()
        │                              (intake closed; buffer intact)
sensors: next send() → Err → break → drop their tx clones
        │
aggregator: recv drains buffer (Some… Some…) → None → final window → break
        │
main: agg.await returns → join sensors → clean exit
```

No hang, no panic, in-flight readings preserved.

---

## Final reference implementation (`src/main.rs`)

```rust
use tokio::sync::mpsc::{Receiver, Sender};
use tokio::sync::watch::Receiver as WatchReceiver;
use tokio::time::{sleep, Duration};

#[derive(Debug)]
#[allow(dead_code)]                       // sensor_id unused until per-sensor stats
struct Reading {
    sensor_id: usize,
    value: f64,
}

async fn sensor(id: usize, tx: Sender<Reading>) {
    loop {
        sleep(Duration::from_millis(300)).await;
        let value = id.pow(2) as f64 + 28.8876;
        if tx.send(Reading { sensor_id: id, value }).await.is_err() {
            break;                        // channel closed → stop cleanly
        }
    }
}

fn emit_window(count: usize, sum: f64) {
    let avg = if count > 0 { sum / count as f64 } else { 0.0 };
    println!("window: {count} readings, avg {avg:.2}");
}

/// Consumes sensor readings and emits per-window statistics.
///
/// `select!` multiplexes three events: an incoming reading (tallied into the
/// current 1-second tumbling window), an interval tick (emit + reset), and a
/// shutdown signal (close intake; drain the buffer to `None`).
async fn aggregate(mut rx: Receiver<Reading>, mut shutdown: WatchReceiver<bool>) {
    let mut interval = tokio::time::interval(Duration::from_secs(1));
    let mut readings_in_window = 0usize;
    let mut window_sum = 0.0;

    loop {
        tokio::select! {
            maybe = rx.recv() => {
                match maybe {
                    Some(reading) => {
                        readings_in_window += 1;
                        window_sum += reading.value;
                    }
                    None => {                             // buffer drained → done
                        emit_window(readings_in_window, window_sum);
                        break;
                    }
                }
            }
            _ = interval.tick() => {                      // window elapsed
                emit_window(readings_in_window, window_sum);
                readings_in_window = 0;
                window_sum = 0.0;
            }
            _ = shutdown.changed() => {                   // Ctrl-C → begin drain
                println!("\nshutdown requested — draining in-flight readings…");
                rx.close();                               // stop intake, keep draining
            }
        }
    }
}

#[tokio::main]
async fn main() {
    let (tx, rx) = tokio::sync::mpsc::channel::<Reading>(100);
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let mut handlers = Vec::new();
    for id in 1..=10 {
        let tx = tx.clone();
        handlers.push(tokio::spawn(sensor(id, tx)));
    }
    drop(tx);                                             // so recv can reach None

    let agg = tokio::spawn(aggregate(rx, shutdown_rx));   // run concurrently

    tokio::signal::ctrl_c().await.unwrap();               // one-shot await — no pin/guard
    shutdown_tx.send(true).unwrap();                      // tell the aggregator to drain

    agg.await.unwrap();                                   // wait for graceful drain
    for handle in handlers {
        handle.await.unwrap();                            // surface any sensor panic
    }
}
```

---

## Deep async concepts (the mechanics behind the decisions)

### Polling vs events
A future doesn't "receive events" — the runtime **polls** it ("ready yet?"). `select!` **re-polls every branch on every loop iteration**. So one Ctrl-C event can mean many *polls* of the ctrl_c future. The rule: a future may be polled while it returns `Pending` any number of times, but **must never be polled after it returns `Ready`** (doing so panics).

### Fresh futures vs reused futures in `select!`
- `maybe = rx.recv()` and `_ = shutdown.changed()` are **expressions re-evaluated each iteration** → a **fresh** future every loop. Never polled-after-complete; the macro auto-pins them. Safe without ceremony.
- `_ = &mut ctrl_c` (pinned) is **one future reused** across iterations → it can be polled after it completes → needs the `if !draining` guard to stop polling it. **This asymmetry is why `recv` never errored but a looped pinned `ctrl_c` would.**

### `Pin` — what and why
`Future::poll` takes `self: Pin<&mut Self>` — you can only poll through a **pinned** reference. Async blocks compile to state machines that may hold references **into themselves** (a borrow held across `.await`); if the future *moved* in memory those self-pointers would dangle, so `Pin` forbids the move. Inline futures (`recv()`, every `.await`) are auto-pinned by the compiler/macro; a future created once and reused by `&mut` must be pinned manually with `tokio::pin!`. Without it: a **compile error** (`!Unpin` future can't be polled through `&mut`). (Python needs none of this — its coroutines live on the heap and never move.)

### Hard stop vs graceful drain
Breaking the aggregator immediately on Ctrl-C (dropping `rx`) is a **hard stop** — in-flight/buffered readings are lost, and still-running sensors hit send-failure (panic with `.unwrap()`). Draining via `rx.close()` is the **graceful** path — finish the buffer, lose nothing. "Graceful" specifically means drain-don't-drop; both are valid, chosen by whether losing the last readings is acceptable.

---

## Known limitations

- **Deterministic fake data.** `value = id² + 28.8876` means every window averages the same number (each window samples all sensors evenly). Randomize for realistic output; the mechanics are unaffected.
- **No per-sensor stats.** `sensor_id` rides along in `Reading` but isn't aggregated (hence `#[allow(dead_code)]`). A `HashMap<usize, (count, sum)>` would give per-sensor rollups.
- **Single consumer.** Fine for counting; heavy per-reading work would need a fan-out worker stage (D10).
- **`println!` output only.** No real sink (a real service would emit to a metrics system / Kinesis).
- **Fixed 10 sensors, 1s window, 100-slot buffer.** All hard-coded tuning knobs.

---

## Roadmap

| Status | Item |
|--------|------|
| ✅ L1 | Async foundations (runtime, `async`/`.await`, `spawn`) |
| ✅ L2 | Async fan-in (`mpsc`), named-fn refactor, graceful join |
| ✅ L3 | `select!` + tumbling-window stats |
| ✅ L4 | Consumer-side graceful shutdown (`rx.close()`, Ctrl-C, `watch`) |
| ⏳ future | Per-sensor stats (`HashMap` rollups) |
| ⏳ future | A real sink; randomized/realistic data |
| ⏳ future | Fan-out worker stage for heavy per-reading processing |

**Production reference to study:** Vector (Datadog's Rust observability pipeline) and the tokio docs on `select!`, `mpsc`, and graceful shutdown.
