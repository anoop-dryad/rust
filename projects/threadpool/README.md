# threadpool

A small, reusable **thread pool** built on `std::sync::mpsc` — a fixed set of worker
threads that pull jobs off a shared queue and run them in parallel.

Built as a learning project to go deep on channels, and as a backend primitive that
fixes the "one thread per task" problem (e.g. `textstat`'s `run_dir`, which spawns a
thread per file).

```rust
let pool = ThreadPool::new(4);        // 4 worker threads
for i in 0..8 {
    pool.execute(move || println!("job {i} ran"));
}
```

---

## What problem it solves

Spawning a thread per task does not scale — OS threads are expensive and unbounded
threads exhaust memory. A pool creates **N worker threads once** and feeds them a
**queue of jobs**. It decouples *how much work* from *how many threads*.

Think of a kitchen: N cooks (workers), one order-ticket rail (the channel). Any free
cook grabs the next ticket. You don't hire a cook per order.

Equivalents: Python's `ThreadPoolExecutor(max_workers=N)`, Celery workers on a queue,
or K8s replica pods pulling from SQS — this is that primitive, in Rust.

---

## Architecture

```
                             ┌───────────────────────────────────────────┐
                             │                ThreadPool                 │
      caller                 │                                           │
      ──── execute(job) ────►│         sender: Sender<Job>               │
                             │         workers: Vec<Worker>              │
                             └───────────────────────────────────────────┘
                                                  │
                                                  │send (job)
                                                  ▼
                                   ┌──────────────────────────────┐
                                   │   mpsc channel  (job queue)  │
                                   └───────────────┬──────────────┘
                                                   │
                                        Arc<Mutex<Receiver<Job>>>   (ONE receiver,
                                                   │                 SHARED by all workers)
                 ┌─────────────────────────────────┼─────────────────────────────────┐
                 ▼                                 ▼                                 ▼
          ┌─────────────┐                    ┌─────────────┐                    ┌─────────────┐
          │  Worker 0   │                    │  Worker 1   │                    │  Worker N-1 │
          │  (thread)   │                    │  (thread)   │                    │  (thread)   │
          │  loop {     │                    │  loop {     │                    │  loop {     │
          │   lock      │                    │   lock      │                    │   lock      │
          │   recv()  ──┼── takes one job    │   recv()    │                    │   recv()    │
          │   unlock    │                    │   unlock    │                    │   unlock    │
          │   job()   ──┼── runs it (no lock)│   job()     │                    │   job()     │
          │  }          │                    │  }          │                    │  }          │
          └─────────────┘                    └─────────────┘                    └─────────────┘
```

**Two types:**
- **`ThreadPool`** — the public *manager*: accepts work (`execute`) and owns the `sender`
  + the `workers`.
- **`Worker`** (private) — one OS thread + an `id`, running the receive loop.

**The job type:**
```rust
type Job = Box<dyn FnOnce() + Send + 'static>;
```
A job is a **closure** (behavior + captured data), type-erased behind a boxed trait
object so any closure fits in the queue.
- `FnOnce` — runs once (the most permissive callable bound → accepts any closure)
- `Send`   — safe to move to a worker thread (use `Arc`, never `Rc`)
- `'static`— owns its captures (may run at any later time)
- `Box<dyn>`— closures are unsized/anonymous → heap + trait object

---

## How the mpsc channel works here

An `mpsc` channel has two ends: a `Sender` (jobs go **in**) and a `Receiver` (jobs come
**out**). `mpsc` = **multi-producer, single-consumer**.

```
  execute(job) ──send──►  [ job queue ]  ──recv──►  worker runs job
     (producer)                               (consumer)
```

1. **Submit.** `execute` boxes the closure into a `Job` and calls `sender.send(job)`.
   On an unbounded channel, `send` **never blocks** — it drops the job in the queue and
   returns.
2. **Dispatch.** Each worker loops: it **locks** the shared receiver, calls `recv()` to
   take **one** job, then the lock **releases** (the `MutexGuard` drops at the `;`).
3. **Execute.** The worker runs `job()` **without holding the lock**, so other workers
   can grab the next job meanwhile → **real parallelism**.
4. **Wait.** When the queue is empty, `recv()` **parks the thread** (sleeps, 0% CPU).
   A new `send` **wakes** a sleeping worker. This is a *blocking-wait*, not a busy-wait —
   idle workers cost nothing.

### Why the single receiver is shared (`Arc<Mutex<Receiver>>`)

`mpsc` gives you exactly **one** `Receiver`, and it is not `Clone` — but N workers all
need to pull from the same queue. So:
- **`Arc`** → shared *ownership* of the one receiver across threads,
- **`Mutex`** → only one worker reads at a time (serializes `recv`).

At any instant, only one worker is "on watch" (holding the lock, parked in `recv`); the
rest are either running jobs or waiting for the lock. **Dispatch** is serialized through
the lock (near-instant); **execution** is fully parallel. *(This `Mutex` is exactly what
`crossbeam-channel` removes in Layer 4 — its receiver clones freely.)*

### The loop vs. iterator detail

A worker uses `loop { let job = …recv()…; job(); }` — **not** `while let` and **not**
`for job in receiver`. Both of those hold the lock for the *whole* loop body, which would
serialize execution (only one worker ever runs). Lock → take **one** → unlock → run.

---

## Usage

```rust
use threadpool::ThreadPool;

fn main() {
    let pool = ThreadPool::new(4);
    for i in 0..8 {
        pool.execute(move || println!("job {i} ran"));
    }
    std::thread::sleep(std::time::Duration::from_secs(1)); // Layer-1 hack (see roadmap)
}
```

Run the demo:
```bash
cargo run                 # if demo is the only binary
# or
cargo run --bin demo      # src/bin/demo.rs
```

Output order varies every run — that interleaving **is** the parallelism.

---

## Roadmap & status

| Layer | Feature | Status |
|------:|---------|--------|
| **1** | Core pool: `new`, `execute`, worker receive-loop | ✅ **Done** |
| **2** | Graceful shutdown: `Drop` + `join`, `Option<JoinHandle>` + `.take()`, break loop on `recv` `Err` | ⬜ Planned |
| **3** | Bounded queue / backpressure via `sync_channel` | ⬜ Planned |
| **4** | Swap `std::mpsc` → `crossbeam-channel` (clonable receiver, drop the `Mutex`, `select!`) | ⬜ Planned |

### Known limitations (end of Layer 1)
- **No graceful shutdown** — the `sleep` hack is needed; `recv().unwrap()` panics on drop. *(Layer 2)*
- **Dispatch serialized through a `Mutex`** — `std::mpsc` single-consumer. *(Layer 4)*
- **Unbounded queue** — no backpressure. *(Layer 3)*
- **A panicking job kills its worker thread.** Not yet handled.
- Fields `workers` / `id` are write-only until Layer 2's `Drop` reads them.

---

## Design notes

Full design reasoning and alternatives are in [`ADR.md`](./ADR.md) — including why a
closure (vs. a trait object or a serializable message), why the sender lives in the pool
and the receiver in the workers, the `let` vs `while let` lock gotcha, and the contrast
with `textstat`'s fan-in design.
