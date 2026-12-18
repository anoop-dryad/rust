# sensorhub

An **async telemetry aggregator** in Rust, built on tokio. Many sensors stream readings concurrently; one aggregator merges them, emits per-window statistics (tumbling windows), and shuts down **gracefully** on Ctrl-C — draining in-flight data, losing nothing.

It's a scaled-down **MQTT → Kinesis ingestion service**: the kind of data-plane infra software that sits between field devices and a stream. Project C of a Rust concurrency series, and the first **async** one (after the thread-based `threadpool` and `logpipe`).

---

## Why async (and not threads)?

This is the whole reason sensorhub exists as a separate project:

> **Threads parallelize *work*. Async multiplexes *waiting*.**

| Your work is… | Use | Because |
|---|---|---|
| **CPU-bound** (parsing, hashing) | **threads** | real parallelism across cores |
| **I/O-bound + many tasks** (thousands of sensor connections) | **async** | tasks are cheap and mostly *waiting* on I/O |

Telemetry ingestion is many connections, each mostly idle waiting for data. 1000 OS threads = gigabytes of stack + scheduler thrash. 1000 async **tasks** parked on `.await` = nearly free. That's async's home turf — and it's why a real ingestion service is written this way.

---

## Architecture

```
  sensor 0 ─┐
  sensor 1 ─┤   each an async task,                ┌───────────────┐
  sensor 2 ─┤   sending on tx.clone()              │   main        │
    …       ├──────────────►╔═══════════════╗      │  waits on     │
  sensor 9 ─┘               ║ tokio mpsc    ║      │  Ctrl-C       │
                            ║ channel(100)  ║      └──────┬────────┘
                            ║ (fan-in,      ║             │ watch::send(true)
                            ║  single-consumer)           ▼
                            ╚═══════╤═══════╝     ┌──────────────┐
                                    ▼             │  shutdown    │
                           ┌───────────────────┐  │ (watch<bool>)│
                           │   aggregate       │  └──────┬───────┘
                           │   select!         │  ◄──────┘
                           │  {                │
                           │    recv  → tally  │──► per-1s window:
                           │    tick  → emit   │     "window: N readings, avg X"
                           │    shutdown→close │
                           │  }                │
                           └───────────────────┘
```

Three event sources, one task, via `tokio::select!`:
- **readings** arrive from the sensors (fan-in over `mpsc`),
- a **timer** ticks every second (emit the window, reset),
- a **shutdown** signal arrives from `main` on Ctrl-C (close intake, drain).

---

## The async model in four pieces

Everything here maps to the threads you already know:

| threads (`threadpool`/`logpipe`) | async (sensorhub) |
|---|---|
| `thread::spawn` | `tokio::spawn` — a lightweight **task**, not an OS thread |
| `handle.join()` | `handle.await` — wait for a task, get its `Result` |
| `thread::sleep()` — **blocks the thread** | `tokio::time::sleep().await` — **yields the task** |
| the OS schedules threads (preemptive) | the tokio runtime schedules tasks (**cooperative** — yields only at `.await`) |
| a normal `fn` runs when called | an `async fn` returns a lazy **`Future`** — runs only when `.await`ed or spawned |

Key idea: **`.await` is the only yield point.** Between awaits a task runs uninterrupted — so a blocking call or tight CPU loop with no `.await` would hog its thread and starve every other task. (That's why `sleep` must be `tokio::time::sleep().await`, never `std::thread::sleep`.)

---

## Windowed aggregation (tumbling windows)

The aggregator keeps a running tally **for the current second only**; each timer tick announces it and resets. Think of a tally-counter at a gate watching two things at once — people walking in (readings) and an alarm that rings every minute (the tick):

```
Time   Event                      Aggregator
0.0s   start                      tally=0, sum=0
0.3s   reading (12)               tally=1, sum=12
0.5s   reading (13)               tally=2, sum=25
0.8s   reading (15)               tally=3, sum=40
1.0s   ⏰ tick                     emit "3 readings, avg 13.3" → reset
1.2s   reading (14)               tally=1, sum=14
2.0s   ⏰ tick                     emit "1 reading, avg 14.0" → reset
```

Notes:
- **The first tick fires immediately** — your first window prints `0 readings` before data arrives. Expected.
- **The timer runs on its own clock**, regardless of data. A quiet stretch emits empty windows — and for a sensor network that's often the *most important* signal (sensors went dark). Suppress empties only if silence is uninteresting.

---

## Handling a burst (backpressure)

If 1000 sensors fire at once into the `bounded(100)` channel:

```
0.2s   1000 sensors send
       → 100 fill the buffer
       → 900 tasks BLOCK on send().await  (parked, waiting for a slot)
0.2s+  aggregator drains: recv → tally → a slot frees → a blocked sender slots in → …
       (loops ~1000× in a fraction of a ms — counting is trivial)
1.0s   ⏰ tick → "window: 1000 readings"
```

Nothing is lost (overflow is held as *parked senders*, not dropped), memory is capped at ~buffer size, and all 1000 land in one window. An **unbounded** channel would instead spike memory under a burst. The single consumer is fine here because the work is trivial — heavy per-reading work would call for a fan-out worker stage.

---

## Graceful shutdown (the production pattern)

Real sensors are **external devices you don't control** — you can't tell them to stop. So graceful shutdown is entirely on **your** side: stop accepting new work, drain what's in flight, exit without errors. The key tool is **`rx.close()`**:

- new sends are **rejected** (`send` returns `Err`),
- but the buffer still **drains** (`recv` returns the remaining readings, then `None`).

The choreography:

```
Ctrl-C → main: shutdown_tx.send(true)
       → aggregator: shutdown.changed() fires → rx.close()
       → sensors: next send() → Err → break (no panic) → drop their tx
       → aggregator: drains buffer → None → final window → done
       → main: agg.await → join sensors → clean exit
```

Two design choices worth calling out:
- **Ctrl-C is handled in `main`**, once (`tokio::signal::ctrl_c().await`), not inside the aggregator's loop. A one-shot event awaited once needs no `Pin` and no fire-once guard — the aggregator just watches a `watch<bool>` whose `changed()` is a fresh future each loop.
- **The aggregator is spawned**, so `main` can run it *and* wait on Ctrl-C concurrently. (Awaiting it inline would trap `main` in the loop and it could never hear Ctrl-C.)

> **`rx.close()` is graceful (drain-don't-drop).** Breaking the aggregator immediately instead would be a *hard stop* — it loses buffered data and panics still-running sensors. Both are valid; "graceful" means draining first.

---

## Usage

Binary crate — you run it and watch it stream:

```bash
cargo run
# window: 0 readings, avg 0.00      ← first immediate tick
# window: 30 readings, avg 67.39    ← streaming…
# window: 30 readings, avg 67.39
#  … press Ctrl-C …
# shutdown requested — draining in-flight readings…
# window: 7 readings, avg 67.39     ← final drained batch, then clean exit
```

Named `async fn`s (`sensor`, `aggregate`) are the testable surface — drive `aggregate` from a `#[tokio::test]` by sending readings on a channel and asserting on the output.

---

## Dependencies

```toml
[dependencies]
tokio = { version = "1", features = ["full"] }   # trim to rt-multi-thread,macros,time,sync for a real build
```

---

## Roadmap

- ✅ **L1** async foundations · ✅ **L2** fan-in + graceful join · ✅ **L3** `select!` + windows · ✅ **L4** graceful shutdown
- ⏳ per-sensor stats (`HashMap` rollups) · a real sink · randomized data · fan-out worker stage for heavy processing

## Known limitations

- **Deterministic fake data** (`id² + 28.8876`) → every window averages the same value; randomize for realistic output.
- **No per-sensor breakdown** (`sensor_id` rides along but isn't aggregated — hence `#[allow(dead_code)]`).
- **Single consumer** — fine for counting; heavy per-reading work needs fan-out.
- **`println!` output, fixed 10 sensors / 1s window / 100-slot buffer** — all hard-coded.

---

*Full design rationale, every decision, and the deep-dive on `Pin` / polling / spawn-vs-await: see `sensorhub-ADR.md`.*
