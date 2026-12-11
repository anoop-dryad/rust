# threadpool

A small, reusable **thread pool** in Rust — a fixed set of worker threads that pull jobs
off a shared queue and run them in parallel, with **graceful shutdown**, **panic
isolation**, **backpressure**, and an **idle timer**. Built on **`crossbeam-channel`**
(lock-free MPMC).

A learning project to go deep on channels and thread coordination, and a backend primitive
that fixes the "one thread per task" problem (e.g. `textstat`'s `run_dir`, which spawns a
thread per file).

```rust
let pool = ThreadPool::new(4);                 // 4 worker threads
for i in 0..8 {
    pool.execute(i, move || { /* work */ });   // (job_id, closure)
}
// pool drops at end of scope → waits for all jobs → clean shutdown
```

> This README describes the **final design** (after Layer 4). The pool was built in four
> layers; earlier ones used `std::mpsc` + `Arc<Mutex<Receiver>>`, which Layer 4 replaced
> with `crossbeam-channel`. The full layer-by-layer reasoning is in [`ADR.md`](./ADR.md).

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
  caller ──execute(id, job)──►  ThreadPool { sender, workers }
                                       │ send(Task)
                                       ▼
                        ┌──────────────────────────────────┐
                        │  crossbeam channel                │
                        │  (bounded, MPMC job queue)        │
                        └─────────────────┬────────────────┘
                                          │  each worker holds its OWN Receiver clone
          ┌───────────────────────────────┼───────────────────────────────┐
          ▼                               ▼                               ▼
    ┌─────────────┐                 ┌─────────────┐                 ┌─────────────┐
    │  Worker 0   │                 │  Worker 1   │                 │  Worker N-1 │
    │  (thread)   │                 │  (thread)   │                 │  (thread)   │
    │  loop {     │                 │  loop {     │                 │  loop {     │
    │   select! { │                 │   select! { │                 │   select! { │
    │    recv ────┼── a Task        │    recv     │                 │    recv     │
    │    timer    │                 │    timer    │                 │    timer    │
    │   }         │                 │   }         │                 │   }         │
    │   job()     │                 │   job()     │                 │   job()     │
    │  }          │                 │  }          │                 │  }          │
    └─────────────┘                 └─────────────┘                 └─────────────┘

   No Mutex — crossbeam's Receiver is clonable, so each worker recv()s directly.
   Each Task is delivered to exactly ONE worker: dispatch is lock-free, execution parallel.
```

**Two types:**
- **`ThreadPool`** — the public *manager*: accepts work (`execute`) and owns the `sender`
  + the `workers`.
- **`Worker`** (private) — one OS thread + an `id`, running the receive loop.

**What flows through the channel — a `Task`:**
```rust
type Job = Box<dyn FnOnce() + Send + 'static>;
struct Task { id: usize, job: Job }        // a job tagged with an id, for tracing
```
`Job` is a **closure** (behavior + captured data), type-erased behind a boxed trait
object so any closure fits in the queue.
- `FnOnce` — runs once (the most permissive callable bound → accepts any closure)
- `Send`   — safe to move to a worker thread (use `Arc`, never `Rc`)
- `'static`— owns its captures (may run at any later time)
- `Box<dyn>`— closures are unsized/anonymous → heap + trait object

---

## How the channel works

A channel has two ends: a `Sender` (jobs go **in**) and a `Receiver` (jobs come **out**).
crossbeam's channel is **MPMC** — both ends clone freely.

```
  execute(id, job) ──send──►  [ bounded job queue ]  ──recv──►  worker runs job
     (producer)                                          (consumer)
```

1. **Submit.** `execute` wraps the closure in a `Task { id, job }` and calls
   `sender.send(task)`. On the **bounded** channel, `send` **blocks** when the buffer is
   full (backpressure — see below).
2. **Dispatch.** Each worker holds its **own `Receiver` clone** and calls `recv()`
   directly — **no lock**. crossbeam delivers each `Task` to **exactly one** worker.
3. **Execute.** The worker runs `job()` (inside `catch_unwind` — see Panic isolation).
4. **Wait.** When the queue is empty, `recv()` **parks the thread** (sleeps, 0% CPU); a
   new `send` **wakes** a worker. A *blocking-wait*, not a busy-wait. Meanwhile the
   worker's `select!` idle timer ticks (see Idle timer).

### Why there's no `Mutex` (the std::mpsc → crossbeam evolution)

Earlier layers used `std::mpsc`, whose `Receiver` is **single-consumer** and **not
`Clone`**. To let N workers share one queue, the receiver had to be wrapped in
`Arc<Mutex<Receiver>>` — only one worker could `recv()` at a time, so **dispatch was
serialized through a lock**.

`crossbeam-channel`'s `Receiver` is **`Clone` + `Send + Sync`**, so each worker holds its
own clone and `recv()`s concurrently — the `Mutex` is **deleted**, and dispatch is
lock-free. (A side effect: `while let Ok(..) = receiver.recv()` — which was a *trap* under
the `Mutex` because it held the guard for the whole loop body — becomes valid once the lock
is gone. The final loop uses `select!` instead, to also watch the idle timer.)

*(`std::sync::mpmc` would give the same clonable receiver with no external crate, but it's
still nightly-only. std `mpsc` is crossbeam-backed since Rust 1.67, yet keeps a
single-consumer API, so its receiver still isn't `Clone`.)*

---

## Graceful shutdown

Dropping the pool **waits for all queued and in-flight jobs to finish**, then exits
cleanly — no lost work, no `sleep` hacks, no panics.

```rust
impl Drop for ThreadPool {
    fn drop(&mut self) {
        drop(self.sender.take());              // 1. close the channel
        for worker in &mut self.workers {
            if let Some(thread) = worker.thread.take() {
                thread.join().unwrap();        // 2. wait for the worker to finish
            }
        }
    }
}
```

The mechanics:
- **Close the channel first, then join.** Dropping the sender makes `recv()` drain the
  remaining queued tasks (they are *not* discarded), then return `Err`, which breaks the
  worker loop. If you joined *before* closing, workers would block on `recv()` forever →
  deadlock.
- **`Option<T>` + `.take()`** on both `sender` and `thread`. `Drop::drop(&mut self)` only
  *borrows* `self`, and you can't move a field out of a borrow. `.take()` swaps the value
  out for `None` and hands you the owned value — the only way to consume a field
  (`join` consumes the handle; the sender must be dropped) from `&mut self`.
- **`join()`** blocks until each worker's thread finishes — this is how the pool "waits"
  (unlike `textstat`, which waited via a blocking `rx.into_iter().collect()`).

### Job tracing

Each job is tagged with an id (`Task { id, job }`) so a single atomic log line can report
**which worker ran which job** — the same correlation-ID idea used in distributed
tracing:
```
worker 2 ran job 0
worker 0 ran job 1
worker 3 ran job 2
...
```
(Work distribution is intentionally uneven — crossbeam hands each `Task` to whichever
worker is ready. The pool guarantees every job runs exactly once, not even distribution.)

---

## Robustness, backpressure & idle timer

### Panic isolation (`catch_unwind`)

A panicking job **does not kill its worker**. Each job runs inside
`std::panic::catch_unwind`, so a panic is caught, logged, and the worker continues to the
next job:
```rust
let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
match result {
    Ok(())  => println!("worker {id} completed job {job_id}"),
    Err(_)  => eprintln!("worker {id}: job {job_id} panicked — continuing"),
}
```
One bad job is isolated — the other jobs and workers are unaffected, and the pool still
shuts down cleanly. `AssertUnwindSafe` is needed because a `Box<dyn FnOnce()>` isn't
automatically `UnwindSafe`; it's sound here because a panic can't leave the pool
inconsistent (no shared lock is held while a job runs). Only works under the default
`panic = "unwind"`; the default panic hook still prints the panic message to stderr.

### Bounded queue / backpressure

The channel is **bounded**, so a fast producer can't grow the queue without limit:
```rust
let pool = ThreadPool::new(4);            // default bound = 2 × workers
let pool = ThreadPool::with_bound(4, 2);  // 4 workers, shared buffer of 2
```
On a bounded `crossbeam_channel::bounded(bound)`, `execute`'s `send` **blocks** when the
buffer is full until a worker frees a slot — that blocking *is* backpressure, pacing the
producer to the workers. So `execute` is **no longer fire-and-forget**: a saturated pool
slows down whoever submits to it.

- `bound` is a count of **messages** in the **one shared queue** (not per worker) —
  `bound = 2` means at most 2 jobs may sit queued across the whole pool. With `size`
  workers + `bound` buffer, the producer can submit `size + bound` jobs before `send`
  blocks.
- It's the same queue-depth knob as SQS in-flight limits. There's no formula — start at
  `bound = size` (or `2 × size`) for a CPU-bound pool, cap at `memory_budget / task_size`
  for large tasks, then measure and tune.
- Two constructors because **Rust has no default function arguments**: `new(size)` uses a
  default bound (`2 × size`), `with_bound(size, bound)` sets it explicitly — mirroring
  `Vec::new` / `Vec::with_capacity`.
- Alternative strategy: crossbeam's `try_send` returns an error immediately when full
  (**reject / shed load**) instead of blocking (**wait for room**). The pool uses `send`.

### Idle timer (`select!`)

A plain `recv()` can only wait on **one** channel. `select!` lets a worker wait on the
jobs receiver **and** an idle timer at once, reacting to whichever fires first:
```rust
loop {
    select! {
        recv(receiver) -> msg => match msg { Ok(task) => { /* run */ } Err(_) => break },
        recv(after(Duration::from_secs(2))) -> _ => println!("worker {id}: idle 2s"),
    }
}
```
`after(dur)` is a one-shot timer channel, recreated each iteration so the countdown resets
on activity. The idle log is **informational only** — this fixed-size pool does **not**
retire idle workers (that would ratchet the pool to zero). Scale-down *and* scale-up
(elastic autoscaling: core + max + keep-alive, like a k8s HPA) is a **separate future
project**.

---

## Usage

```rust
use threadpool::ThreadPool;

fn main() {
    let pool = ThreadPool::new(4);
    for i in 0..8 {
        pool.execute(i, move || println!("job {i} ran"));
    }
    // no sleep needed — pool drops here and joins all workers
}
```

Run the examples:
```bash
cargo run --example demo          # basic run + clean shutdown
cargo run --example panic_loop    # panic isolation (catch_unwind)
cargo run --example backpressure  # bounded send pacing the producer
cargo run --example crossbeam     # select! idle-timer heartbeats
```

Output order varies every run — that interleaving **is** the parallelism.

---

## Roadmap & status

| Layer | Feature | Status |
|------:|---------|--------|
| **1** | Core pool: `new`, `execute`, worker receive-loop | ✅ **Done** |
| **2** | Graceful shutdown (`Drop` + `join`, `Option` + `take`), clean loop exit, `Task` job tracing | ✅ **Done** |
| **3** | Robustness (`catch_unwind` around jobs) + backpressure (bounded channel) | ✅ **Done** |
| **4** | Lock-free dispatch (`crossbeam-channel`, `Mutex` removed) + `select!` idle-timer | ✅ **Done** |
| **5** | Elastic / autoscaling pool (core + max + keep-alive) — *separate future project* | ⬜ Planned |

### Known limitations (end of Layer 4)
Earlier limitations (graceful shutdown, panicking-job isolation, backpressure, `Mutex`-free
dispatch) were resolved in Layers 2–4. What's still open at the finished fixed-size pool:
- **No elastic scaling** — the pool is fixed-size; the `select!` idle timer only logs.
  Autoscaling (core + max + keep-alive) is a *separate future project*.
- **`execute` takes a caller-supplied `job_id`** — could auto-assign with an `AtomicUsize`.
- **`join().unwrap()` in `Drop`** — a latent footgun, now largely moot (job panics are
  caught; no `Mutex` left to poison), but a worker panic would still propagate into `Drop`.
- **A fresh `after()` timer per loop iteration** — harmless here; reuse one under high load.

---

## Design notes

Full design reasoning and alternatives are in [`ADR.md`](./ADR.md) — including why a
closure (vs. a trait object or a serializable message), why the sender lives in the pool
and the receiver in the workers, the `std::mpsc` → `crossbeam` evolution and the `while
let` lock gotcha, `select!`, and the contrast with `textstat`'s fan-in design.
