# ADR-001: Thread Pool — Layer 1 Design

- **Status:** Accepted — Layer 1 complete (2026-12-09)
- **Scope:** `threadpool` crate, Layer 1 (core pool: construction + job dispatch + execution)
- **Context:** A learning project to go deep on `std::sync::mpsc` channels and thread coordination, and to produce a reusable backend primitive. It also fixes a real weakness in an earlier project (`textstat`), which spawns **one thread per file** — this pool caps concurrency at a fixed number of workers instead.

---

## Context

A thread pool solves one problem: **spawning a thread per task does not scale.** OS threads are expensive to create and tear down, and unbounded threads exhaust memory and thrash the scheduler. A pool creates a **fixed set of worker threads once** and feeds them a **queue of jobs**. It **decouples "how much work" from "how many threads."**

Mental model — a restaurant kitchen: N cooks (worker threads), one order-ticket rail (the channel). Orders stream in; any free cook grabs the next ticket. You don't hire a cook per order.

Equivalents the reader may already know:
- Python `concurrent.futures.ThreadPoolExecutor(max_workers=N)` — this crate *is* that primitive, built from scratch.
- Celery / Django workers consuming a task queue — same shape, bigger scale.
- Kubernetes: a Deployment with N replica pods pulling from SQS/Kinesis — the distributed version.

---

## Decisions

### 1. A **library crate**, not a service or product binary

**Decision:** Build as a `--lib` crate exposing a `ThreadPool` type. A demo lives in `src/bin/demo.rs` (or `examples/`) for manual runs.

**Rationale:** A thread pool is a *primitive* that other code calls — it has no `main()` as its product. The public API (`ThreadPool::new`, `execute`) is the deliverable. Contrast with `textstat`, which was an *application* (a user-facing CLI was the product).

**Note on demo placement:** a bare `src/demo.rs` is **not** a runnable target — Cargo only recognizes `src/main.rs` (default binary) and `src/bin/*.rs` (named binaries). To have a file literally named `demo.rs` that runs, it must live at `src/bin/demo.rs`. `examples/demo.rs` is the idiomatic home for a *library* usage demo (not built as part of `cargo build`, signals "usage example").

---

### 2. Two structs: `ThreadPool` (manager) + `Worker` (execution unit)

**Decision:**
```rust
pub struct ThreadPool { workers: Vec<Worker>, sender: mpsc::Sender<Job> }
struct Worker { id: usize, thread: JoinHandle<()> }   // private
```

**Rationale — separation of responsibility:**
- `ThreadPool` is the **public manager** — accepts work (`execute`) and manages lifecycle (create workers; join them on shutdown). The user holds this.
- `Worker` is a **private unit of execution** — one OS thread + an id, running the receive loop. The user never sees it.

**Alternative considered:** one struct holding `Vec<JoinHandle<()>>` directly (the Rust Book starts here). Rejected because:
1. **Identity** — a bare `JoinHandle` has no id; `Worker { id, thread }` enables logging ("worker 3 picked up a job").
2. **Room to grow** — Layer 2 shutdown needs `Option<JoinHandle>` so the handle can be `.take()`n out during `Drop`; bundling `id` + `Option<handle>` in a struct is far cleaner than parallel vectors.

**Principle:** the manager *orchestrates*; the worker *executes*.

---

### 3. A job is `type Job = Box<dyn FnOnce() + Send + 'static>`

**Decision:** Jobs are **closures**, type-erased behind a boxed trait object.

**Why a closure?** A unit of deferred work = **behavior + the data it needs**. A closure bundles both: `pool.execute(move || process(file, config))` carries *what to do* and *the data to do it to*. The pool doesn't need to know what the job does — only "a thing I can call once."

**Why each bound:**
- **`FnOnce`** — a job runs **once** and is consumed. It is the *most permissive* callable bound: every closure qualifies as `FnOnce` (the ladder `Fn → FnMut → FnOnce`, each implies the next), so requiring `FnOnce` accepts **any** closure. Requiring `Fn` would *reject* jobs that consume their captures (e.g. move a `String` into a DB write). Rule: **require the least capability you need.**
  - Mechanism: `FnOnce::call_once(self)` takes `self` **by value** → calling consumes the closure → can't call twice. (`Fn::call(&self)`, `FnMut::call_mut(&mut self)` borrow, so they're reusable.)
- **`Send`** — the closure is created on one thread and executed on a *worker* thread, so it crosses a thread boundary and must be safe to transfer. `Send` is an **auto trait** (compiler-derived); a closure is `Send` iff everything it captures is `Send`. Capturing an `Rc` makes it `!Send` (non-atomic refcount → data race) → compile error; the fix is `Arc`.
- **`'static`** — the worker may run the job at any later time, so it cannot borrow anything that might be dropped; it must **own** its captures (or reference `'static` data).

**Why `Box<dyn ...>`?** Every closure has a unique, anonymous, unknown-size type. To store *different* closures in one channel you need a **trait object** (`dyn FnOnce`), which is unsized → box it onto the heap (a known pointer size). A closure *is* an anonymous trait object; `Box<dyn FnOnce()>` is the ergonomic way to get one without declaring a named type.

**Alternatives considered:**
| Approach | Trade-off |
|---|---|
| Closure `Box<dyn FnOnce()>` (chosen) | most flexible — accepts any work; opaque (can't inspect/serialize) |
| Function pointer `fn()` | can't capture data — useless for "process *this*"; a strict subset |
| Trait object `Box<dyn Job>` (command pattern) | more structure, more boilerplate per job |
| Message / enum `enum Task {...}` | inspectable & **serializable**, but rigid (all task types known up front) |

**Key distinction:** a **same-process** pool can use closures (pool and workers share memory). A **cross-process** queue (Celery, SQS, Kinesis) **cannot** — it must serialize a task name + args, because you can't serialize compiled code + a memory snapshot. Same-process → closures; cross-process → serializable messages.

---

### 4. `Sender` lives in `ThreadPool`; `Receiver` goes to the `Worker`s

**Decision:** The pool holds the `Sender`; the workers hold (share) the `Receiver`.

**Rationale — follows the data-flow direction:**
- The pool is the **producer** — `execute` *produces* jobs → producers hold **senders**.
- The workers are the **consumers** — they *consume* jobs → consumers hold **receivers**.

Jobs flow one way: `execute` (pool) → channel → worker loop. Put each channel end with the side that uses it.

---

### 5. The `Receiver` is **not** a struct field (of either struct)

**Decision:** The receiver is created in `new`, wrapped, cloned to the workers, and then the local binding falls out of scope. It is a field of neither `ThreadPool` nor `Worker`.

**Rationale:** **Store in a struct only what that struct will *use later*.**
- The pool uses the `sender` on *every* `execute` call → store it.
- The pool **never reads** the channel — only workers do → no reason to store the receiver.

**Where the receiver actually lives:** it is **captured by each worker's thread closure** (`move ||`) and lives *inside the spawned thread*, kept alive by the `Arc` clones. So it is not a named field anywhere — it is owned by the worker threads' closures.

---

### 6. The receiver is shared as `Arc<Mutex<Receiver<Job>>>`

**Decision:** Wrap the single receiver in `Arc<Mutex<_>>` and give each worker a clone of the `Arc`.

**Rationale:** `mpsc` = **multi-producer, _single_-consumer**. The `Receiver` is not `Clone` and cannot be read from N threads. But N workers all want to pull from one queue. So:
- **`Arc`** — shared *ownership* of the one receiver across threads.
- **`Mutex`** — only one worker reads at a time (serializes `recv`).

**This is the central limitation of `std::mpsc`** and the reason `crossbeam-channel` (whose receiver clones freely) is the planned Layer 4 upgrade.

---

### 7. Worker loop uses `let job = ...; job();` — **not** `while let`

**Decision:**
```rust
loop {
    let job = receiver.lock().unwrap().recv().unwrap();  // lock, take ONE, unlock at `;`
    job();                                                // run WITHOUT the lock
}
```

**Rationale — lock release timing.** The `MutexGuard` is a *temporary*. In the `let job = ...;` form it is dropped at the semicolon, so **the lock releases before `job()` runs** → other workers can grab the next job while this one works → **real parallelism**.

**The trap:** `while let Ok(job) = receiver.lock().unwrap().recv()` keeps the guard alive for the whole loop body → the lock is held *during* `job()` → all jobs run **serially**, defeating the pool. This is a well-known Rust Book gotcha.

---

### 8. Thread + loop on the receive side (contrast with `textstat`)

**Decision:** Each worker is a spawned thread running an infinite `loop` that receives and runs jobs.

**Rationale — the work moved from the sender side to the receiver side:**

| | `textstat` (`run_dir`) | `threadpool` |
|---|---|---|
| Where work runs | in the **senders** (spawned threads analyze files) | in the **receivers** (workers run jobs) |
| Pattern | fan-**in** | fan-**out** |
| Consumer owns `rx`? | **yes** (sole owner) | **no** (shared `Arc<Mutex>`) |
| Receive style | **iterate** `rx.into_iter()` | **loop + lock + recv** |
| Threads per job | one thread per file | many jobs per thread (looping) |
| Who blocks waiting | main thread (collector) | nobody — producer stays free |

- **Why threads:** workers must run **in parallel**, and `execute` must stay non-blocking. `textstat` could receive on the main thread only because its parallelism was on the *send* side.
- **Why a loop:** a pool worker is **long-lived** — it handles *many* jobs (N threads, M ≫ N jobs). `textstat`'s threads were one-shot (one analysis, then exit). The loop is what lets a fixed N workers drain an arbitrarily long queue.
- **Why not `for job in receiver` (iterator):** `textstat` could iterate because its main thread *owned* `rx` outright. Here the receiver is shared behind `Arc<Mutex>`; iterating would hold the lock for the whole loop → only one worker ever runs → no parallelism (same gotcha as #7). So: lock → `recv` **one** → unlock → run.

---

### 9. `execute` is **generic** over `F`, boxing internally

**Decision:**
```rust
pub fn execute<F>(&self, f: F) where F: FnOnce() + Send + 'static {
    let job: Job = Box::new(f);
    self.sender.send(job).unwrap();
}
```

**Rationale — caller ergonomics.** A non-generic `execute(&self, job: Job)` would force every caller to write `pool.execute(Box::new(|| ...))`. Making it generic lets callers pass a **bare closure** (`pool.execute(|| ...)`); `execute` does the boxing. The `where` bounds mirror `Job`'s exactly because `f` must qualify to *become* a `Job`. The `: Job` annotation triggers the unsized coercion `Box<F>` → `Box<dyn FnOnce()...>`.

---

### 10. Blocking model: `send` is non-blocking; `recv` **sleeps** (blocking-wait, not busy-wait)

- **Sender side** (`execute` → `send`): on an **unbounded** channel, `send` returns immediately — drops the job in the queue and moves on. The producer never waits.
- **Receiver side** (`recv`): **blocks** when the queue is empty — but by **parking the thread** (OS sleep, **0% CPU**), not spinning. When a job is sent, the channel **wakes** a sleeping worker.

**The loop does not spin.** It is a *blocking-wait*, not a *busy-wait*:
- busy-wait = tight loop repeatedly checking → wastes CPU ❌
- blocking-wait = sleep until signaled (`recv` does this) ✅

With the shared receiver, at any moment only **one** worker holds the lock and is parked *in* `recv` (on watch); the others are parked trying to acquire the lock. On a job arrival: the watcher's `recv` returns → the lock releases (guard dropped) → it runs `job()` unlocked → the next worker becomes the watcher. **Dispatch** is serialized through the lock (near-instant); **execution** is fully parallel.

---

### 11. Workers are stored to control thread **lifecycle**

**Decision:** `ThreadPool` keeps `workers: Vec<Worker>` even though Layer 1 never *reads* it (hence the current `field is never read` warning).

**Rationale:** The pool holds the `JoinHandle`s so Layer 2's `Drop` can **`join()`** each thread and wait for in-flight work before exit.

**Mechanism:** dropping a `JoinHandle` **detaches** the thread (it keeps running; you lose the handle) — it does *not* stop or join it. (Rust detaches; C++ `std::terminate`s on a dropped joinable thread.) Without stored handles, Layer 1 would still *run* jobs on detached threads, but the pool could never wait for them → no clean shutdown. The field is **write-only until Layer 2 reads it**; `#[allow(dead_code)]` is a temporary silence, removed once `Drop` exists.

---

### 12. `.unwrap()` on `send` / `recv` — Layer 1 simplification

**Decision:** Both `send` and `recv` are `.unwrap()`ed for now.

**Rationale / known consequence:**
- `send` only `Err`s if all receivers are gone (channel disconnected) — can't happen while workers loop forever, so `.unwrap()` is safe in Layer 1.
- `recv().unwrap()` **will panic on shutdown**: when the pool drops and the sender goes away, `recv` returns `Err`, and `.unwrap()` panics in every worker. **This is the main thing Layer 2 fixes** (graceful break on `Err`).

---

### 13. `usize` for `size` and `id`

Counts and indices are conventionally `usize` (matches `.len()`, `Vec` indexing, `thread` APIs), avoiding casts.

---

### 14. Graceful shutdown via `impl Drop for ThreadPool`
 
When the pool is dropped, it must **wait for in-flight and queued work to finish**, then let the workers exit cleanly — not detach them mid-job. `Drop` does two things, **in this order**:
```rust
impl Drop for ThreadPool {
    fn drop(&mut self) {
        drop(self.sender.take());              // 1. close the channel
        for worker in &mut self.workers {
            if let Some(thread) = worker.thread.take() {
                println!("shutting down worker {}", worker.id);
                thread.join().unwrap();        // 2. wait for the worker to finish
            }
        }
    }
}
```
`join()` blocks until a worker thread's closure returns. Closing the channel makes `recv()` **drain the remaining queued jobs** (they are *not* discarded), then return `Err`, which breaks the loop. So shutdown is graceful: no submitted job is lost. Unlike `textstat` — which got "wait for completion" for free from the blocking `rx.into_iter().collect()` — this pool has no blocking receiver on the main side, so it must **explicitly `join`** to wait.
 
### 15. `Option<T>` + `.take()` for both `thread` and `sender`
 
Both the handle and the sender must be **moved/consumed** during shutdown (`join(self)` consumes the handle; the sender must be dropped to close the channel). But `Drop::drop(&mut self)` only *borrows* — and **you cannot move a field out of a `&mut` borrow** (`E0507`): it would leave a hole, and `Drop` always receives `&mut self` (never `self` by value) because Rust still drops the remaining fields afterward.
 
`Option` + `.take()` is the escape hatch: `.take()` swaps the value out for `None` (a valid placeholder) and returns the owned value — needing only `&mut self`, never creating a hole. So:
```rust
sender: Option<mpsc::Sender<Task>>,   // was Sender<Task>
thread: Option<JoinHandle<()>>,       // was JoinHandle<()>
```
Stored as `Some(...)` in the constructors; `execute` reads it with `self.sender.as_ref().unwrap()` (`.as_ref()` turns `&Option<T>` → `Option<&T>` so we *borrow* the sender rather than move it out).
 
This is the general idiom for "I need to own a field while I only have `&mut self`."
 
### 16. In `Drop`, close the channel **before** joining
 
Order is load-bearing. If you join first while the sender still exists, the channel stays open → workers block on `recv()` forever → `join` deadlocks. Drop the sender first so `recv()` returns `Err` and the loops break; *then* join. (The sender would auto-drop eventually, but only *after* `Drop::drop` returns — too late; it must be dropped *during* drop, hence `take()`.)
 
### 17. The worker loop handles `recv()`'s `Err` — the one *expected* failure gets a `match`, not `.unwrap()`
 
```rust
let message = receiver.lock().unwrap().recv();
match message {
    Ok(Task { id: job_id, job }) => { println!("worker {id} ran job {job_id}"); job(); }
    Err(_) => break,                 // channel closed → shutdown signal
}
```
Channel-closed is a **normal, expected** event, so it's handled (break), not unwrapped. This is the `unwrap` philosophy in practice (Decision 20).
 
### 18. A `Task` message struct (`id` + `job`) for job tracing
 
Two `println!`s on different threads (worker-side + job-side) interleave, so you can't tell *which worker ran which job*. Fix: put the whole log in **one** atomic `println!` (a single `println!` call locks stdout, so one line never splits). For that, the worker needs the job's identity → tag each job with an id and carry it through the channel:
```rust
type Job = Box<dyn FnOnce() + Send + 'static>;
struct Task { id: usize, job: Job }        // the channel now carries Task, not Job
```
`execute(job_id, f)` builds a `Task`; the worker destructures `Ok(Task { id: job_id, job })` and prints one atomic `worker {id} ran job {job_id}` line. This is the same **correlation-ID** pattern used in distributed tracing (a request/trace id threaded through logs). A **struct** was chosen over a `(usize, Job)` tuple for readability (`task.id`/`task.job`) and room to grow (priority, submit-time). Destructuring in the match pattern (`Ok(Task { id: job_id, job })`) binds `job` as a local so `job()` calls cleanly — avoiding the `task.job()` gotcha (Rust parses that as a method call; you'd otherwise need `(task.job)()`).
 
### 19. Panic isolation falls out of the lock timing (Decision 7)
 
A panicking `job()` unwinds **only that worker's thread** (thread-local; it does not crash the program). That worker **dies** — its `JoinHandle` now refers to a dead thread, and the pool silently drops to N−1 workers. Crucially, because the lock is **released before `job()` runs** (Decision 7), a panicking job is **not holding the mutex**, so it does **not poison** it → the other workers keep running. Had the lock been held during `job()` (the `while let` bug), one panic would poison the mutex and every other worker's `lock().unwrap()` would panic → the whole pool would cascade-fail. A handled error (a returned `Result::Err`) does **not** kill the worker — only a panic does.
 
### 20. `unwrap` vs `expect` vs `match` — the policy
 
- **Recoverable/expected failure** (I/O, parse, network, channel-closed-on-shutdown) → **handle it** (`match`/`?`). Done for `recv()` (Decision 17).
- **Broken invariant** (can only fail if our own code has a bug) → **`unwrap`/`expect`** and crash. The remaining unwraps are all this kind: `lock().unwrap()` (fails only on a poisoned mutex = another worker already panicked), `sender.as_ref().unwrap()` (sender is only `None` during `Drop`, when `execute` isn't called), `send().unwrap()` (can't fail while workers hold the receiver). Polish step: replace these with `.expect("why this can't fail")` so a surprise panic names the broken invariant.
 
---

## Layer 3 — robustness + backpressure
 
### 21. Robustness: `catch_unwind` so a panicking job doesn't kill its worker
 
Decision 19 noted that a panicking `job()` kills its worker (the thread dies; the pool silently shrinks to N−1). Layer 3 wraps the job call in `std::panic::catch_unwind` so the worker **catches** the panic, logs it, and continues to the next job:
```rust
Ok(Task { id: job_id, job }) => {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
    match result {
        Ok(())  => println!("worker {id} completed job {job_id}"),
        Err(_)  => eprintln!("worker {id}: job {job_id} panicked — continuing"),
    }
}
```
`catch_unwind` turns a panic into `Result<T, Box<dyn Any + Send>>` — the unwind stops *at the catch point* instead of tearing down the thread, so the worker's `loop` survives to the next job.
 
**Why `AssertUnwindSafe`:** `catch_unwind` requires its closure to be `UnwindSafe`, and a `Box<dyn FnOnce()>` is not automatically `UnwindSafe` (it could capture `&mut` state). `AssertUnwindSafe(job)` asserts it's fine — which it is here, because after a job panics we read no state the half-finished job could have corrupted: the mutex was already released before `job()` ran (Decision 7/19), so the pool's invariants are intact. We just log and move on.
 
**Caveat:** this only works under `panic = "unwind"` (the default). With `panic = "abort"` any panic aborts the whole process and `catch_unwind` can't help.
 
**Side benefit:** the worker no longer dies on a job panic, so `join().unwrap()` in `Drop` no longer hits an `Err` from a caught job panic — this tames the Layer 2 footgun (limitation #2 below).
 
**Note:** the default panic hook still prints `thread '...' panicked at ...` to stderr (it runs *before* the unwind); `catch_unwind` does not suppress it. Silence/customize with `std::panic::set_hook` if desired.
 
**Proof (timing-independent):** a `ThreadPool::new(1)` pool where the *first* job panics and later jobs still run proves the single worker survived — a multi-worker test is muddied by scheduling (another worker may grab the later jobs).
 
### 22. Default parameter values via two constructors (`new` / `with_bound`)
 
**Rust has no default function arguments** (unlike Python's `def new(size, bound=4)`). The idiomatic way to offer a default is **two constructors**, mirroring `Vec::new()` / `Vec::with_capacity(n)`:
```rust
pub fn new(size: usize) -> Self { Self::with_bound(size, size) }   // default bound = size
pub fn with_bound(size: usize, bound: usize) -> Self { /* sync_channel(bound) ... */ }
```
`new(size)` keeps the common case simple; `with_bound(size, bound)` exposes the tuning knob. (The alternative — an `Option<usize>` parameter with `buf_size.unwrap_or(default)` — works too, but makes callers pass `None` for "default"; two constructors read cleaner and match std convention. Note `unwrap_or` lives on `Option`, so that form requires the parameter be `Option<usize>`, not a bare `usize`.)
 
### 23. Backpressure: bounded queue via `sync_channel`
 
The Layer 1/2 channel was `mpsc::channel()` — **unbounded** — so a fast producer can pile up an unlimited queue and blow memory, with nothing telling it to slow down. Layer 3 switches to a **bounded** channel:
```rust
let (sender, receiver) = mpsc::sync_channel(bound);   // was mpsc::channel()
sender: Option<mpsc::SyncSender<Task>>,               // Sender → SyncSender
```
`sync_channel(bound)` returns a **`SyncSender`** whose `send` **blocks** when the buffer is full, until a worker `recv`s and frees a slot. That blocking *is* backpressure — the producer is paced to the workers. The **receiver side is unchanged** (`Receiver<Task>`, same `Arc<Mutex<_>>`, same worker loop).
 
**The buffer is the one shared queue, not per-worker.** `bound` is the total depth of the single channel all workers pull from — `bound = 3` means at most 3 jobs may sit queued across the whole pool. With `size` workers + `bound` buffer, the producer can submit `size + bound` jobs (that many executing + queued) before `send` blocks.
 
**Behavior shift:** `execute` is **no longer fire-and-forget** — when the pool is saturated, `execute` *waits*. A slow pool now slows whoever submits to it; that's the point.
 
**Choosing `bound`:** it's a count of **messages**, not bytes. There's no formula — start at `size` (≈ one queued per worker) for a CPU-bound pool, cap at `memory_budget / task_size` when tasks are large, then measure (worker idle time, latency, memory) and tune. Same discipline as tuning SQS in-flight limits / autoscaling consumers on queue depth.
 
**Proof:** with `with_bound(2, 2)` and 500 ms jobs, the producer submits `2 + 2 = 4` jobs instantly, then `execute` stalls ~500 ms per cycle (paced to the 2 workers draining 500 ms jobs). Visible in submit timestamps.
 
### 24. Backpressure strategy: block (`send`) vs. reject (`try_send`)
 
`SyncSender::send` **blocks** when full — the chosen policy (pace the producer, apply full backpressure). The alternative, `SyncSender::try_send`, returns `Err(TrySendError::Full(..))` **immediately** when full — the "**reject / shed load**" policy (e.g. return a 503 to the caller instead of waiting). Block = wait for room; reject = fail fast. The pool uses `send`; `try_send` is noted for a future load-shedding variant.
 
---

## Consequences / Known limitations (end of Layer 2)

1. **The `sleep` hack is gone** — dropping the pool now blocks until all jobs finish, so demos/tests are deterministic (`drop(pool)` then assert; no flakiness).
2. **`join().unwrap()` in `Drop` is a footgun** — if a worker panicked, `join` returns `Err` and this panics *inside* `Drop`; a panic during unwinding can abort the process. Production logs it instead.
3. **A panicking job permanently kills its worker** — the pool shrinks and does not respawn. `std::panic::catch_unwind` around `job()` (so the worker survives and continues) is the Layer 3 robustness step.
4. **Dispatch is serialized through a `Mutex`** (`std::mpsc` single-consumer). → Layer 4 (`crossbeam-channel`).
5. **Unbounded queue** — no backpressure. → Layer 3 (`sync_channel`).
6. **`execute` requires the caller to supply a `job_id`** — could auto-assign with an `AtomicUsize` counter instead.

---

## Roadmap

- **Layer 1 ✅** — core pool: `new`, `execute`, worker loop.
- **Layer 2 ✅** — graceful shutdown (`Drop` + `join`, `Option` + `take`, close-before-join), clean loop exit on `recv` `Err`, and `Task`-based job tracing.
- **Layer 3 ✅** — robustness (`catch_unwind` around jobs) + backpressure (bounded `sync_channel`, `new`/`with_bound` constructors, block-vs-`try_send`).
- **Layer 4** — swap `std::mpsc` for `crossbeam-channel` (clonable receiver → drop the `Mutex`; `select!`).

---
