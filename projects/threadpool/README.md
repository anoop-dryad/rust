# threadpool

A small, reusable **thread pool** built on `std::sync::mpsc` — a fixed set of worker
threads that pull jobs off a shared queue and run them in parallel.

Built as a learning project to go deep on channels, and as a backend primitive that
fixes the "one thread per task" problem (e.g. `textstat`'s `run_dir`, which spawns a
thread per file).

```rust
let pool = ThreadPool::new(4);                 // 4 worker threads
for i in 0..8 {
    pool.execute(i, move || { /* work */ });   // (job_id, closure)
}
// pool drops at end of scope → waits for all jobs → clean shutdown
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
                             │                                           │
  caller──execute(id, job)──►│         sender: Sender<Task>              │
                             │         workers: Vec<Worker>              │
                             └───────────────────────────────────────────┘
                                                  │
                                                  │send (Task)
                                                  ▼
                                   ┌──────────────────────────────┐
                                   │   mpsc channel  (job queue)  │
                                   └───────────────┬──────────────┘
                                                   │
                                        Arc<Mutex<Receiver<Task>>>   (ONE receiver,
                                                   │                 SHARED by all workers)
                 ┌─────────────────────────────────┼─────────────────────────────────┐
                 ▼                                 ▼                                 ▼
          ┌─────────────┐                    ┌─────────────┐                    ┌─────────────┐
          │  Worker 0   │                    │  Worker 1   │                    │  Worker N-1 │
          │  (thread)   │                    │  (thread)   │                    │   (thread)  │
          │             │                    │             │                    │             │
          │  loop {     │                    │  loop {     │                    │  loop {     │
          │   lock      │                    │   lock      │                    │   lock      │
          │   recv()    │                    │   recv()    │                    │   recv()    │
          │   unlock    │                    │   unlock    │                    │   unlock    │
          │   job()     │                    │   job()     │                    │   job()     │
          │  }          │                    │  }          │                    │  }          │
          └─────────────┘                    └─────────────┘                    └─────────────┘

          Each worker:  lock → recv() ONE Task → unlock → run job() WITHOUT the lock
          dispatch is serialized by the Mutex; execution runs in parallel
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

## How the mpsc channel works here

An `mpsc` channel has two ends: a `Sender` (jobs go **in**) and a `Receiver` (jobs come
**out**). `mpsc` = **multi-producer, single-consumer**.

```
  execute(job) ──send──►  [ job queue ]  ──recv──►  worker runs job
     (producer)                               (consumer)
```

1. **Submit.** `execute` wraps the closure in a `Task { id, job }` and calls
   `sender.send(task)`. On an unbounded channel, `send` **never blocks**.
2. **Dispatch.** Each worker loops: **lock** the shared receiver, `recv()` **one** task,
   then the lock **releases** (the `MutexGuard` drops at the `;`).
3. **Execute.** The worker runs `job()` **without the lock**, so other workers grab the
   next task meanwhile → **real parallelism**.
4. **Wait.** When the queue is empty, `recv()` **parks the thread** (sleeps, 0% CPU); a
   new `send` **wakes** a sleeping worker. A *blocking-wait*, not a busy-wait.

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
(Work distribution is intentionally uneven — whichever worker wins the lock grabs the
next task. The pool guarantees every job runs exactly once, not even distribution.)
 
---

## Robustness & backpressure
 
### Panic isolation (`catch_unwind`)
 
A panicking job **no longer kills its worker**. Each job is run inside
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
automatically `UnwindSafe`; it's sound here because the mutex is already released before
`job()` runs, so a panic can't leave the pool inconsistent. (Only works under the default
`panic = "unwind"`; the default panic hook still prints the panic message to stderr.)
 
### Bounded queue / backpressure (`sync_channel`)
 
The channel is **bounded**, so a fast producer can't grow the queue without limit:
```rust
let pool = ThreadPool::new(4);            // default bound
let pool = ThreadPool::with_bound(4, 2);  // 4 workers, shared buffer of 2
```
With a bounded channel (`mpsc::sync_channel(bound)` → a `SyncSender`), `execute`'s `send`
**blocks** when the buffer is full until a worker frees a slot — that blocking *is*
backpressure, pacing the producer to the workers. So `execute` is **no longer
fire-and-forget**: a saturated pool slows down whoever submits to it.
 
- `bound` is a count of **messages** in the **one shared queue** (not per worker) —
  `bound = 2` means at most 2 jobs may sit queued across the whole pool. With `size`
  workers + `bound` buffer, the producer can submit `size + bound` jobs before `send`
  blocks.
- It's the same queue-depth knob as SQS in-flight limits. There's no formula — start at
  `bound = size` for a CPU-bound pool, cap at `memory_budget / task_size` for large
  tasks, then measure and tune.
- Two constructors because **Rust has no default function arguments**: `new(size)` uses a
  default bound, `with_bound(size, bound)` sets it explicitly — mirroring `Vec::new` /
  `Vec::with_capacity`.
- Alternative strategy: `SyncSender::try_send` returns an error immediately when full
  (**reject / shed load**) instead of blocking (**wait for room**). The pool uses `send`.
 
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
| **2** | Graceful shutdown (`Drop` + `join`, `Option` + `take`), clean loop exit, `Task` job tracing | ✅ **Done** |
| **3** | Robustness (`catch_unwind` around jobs) + backpressure (`sync_channel`) | ✅ **Done** |
| **4** | Swap `std::mpsc` → `crossbeam-channel` (clonable receiver, drop the `Mutex`, `select!`) | ⬜ Planned |

---

### Known limitations (end of Layer 2)
- **A panicking job permanently kills its worker** (pool shrinks, no respawn). The lock
  timing keeps it from poisoning the mutex, so the *other* workers survive. *(Layer 3: `catch_unwind`.)*
- **`join().unwrap()` in `Drop`** panics if a worker panicked — risky inside a drop.
- **Dispatch serialized through a `Mutex`** — `std::mpsc` single-consumer. *(Layer 4.)*
- **Unbounded queue** — no backpressure. *(Layer 3.)*
- `execute` requires the caller to pass a `job_id` (could auto-assign with `AtomicUsize`).

---

## Design notes

Full design reasoning and alternatives are in [`ADR.md`](./ADR.md) — including why a
closure (vs. a trait object or a serializable message), why the sender lives in the pool
and the receiver in the workers, the `let` vs `while let` lock gotcha, and the contrast
with `textstat`'s fan-in design.
