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

### 1. This is a **library crate**, not a service or product binary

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

## Consequences / Known limitations (end of Layer 1)

1. **No graceful shutdown.** The `sleep` hack is required in demos/tests; `recv().unwrap()` panics on drop. → Layer 2 (`Drop` + `join`).
2. **Dispatch serialized through a `Mutex`.** `std::mpsc` single-consumer forces `Arc<Mutex<Receiver>>`; dispatch (not execution) goes through the lock. → Layer 4 (`crossbeam-channel`, lock-free MPMC, plus `select`).
3. **Unbounded queue.** No backpressure; a fast producer can grow the queue without limit. → Layer 3 (`sync_channel` / bounded).
4. **Panic in a job kills its worker thread** (the closure panics → the worker thread unwinds and exits). Not yet handled.
5. **Fields `workers` / `id` are write-only** until Layer 2 gives them readers.

---

## Roadmap

- **Layer 1 ✅** — core pool: `new`, `execute`, worker loop (this ADR).
- **Layer 2** — graceful shutdown: `Drop for ThreadPool` + `Option<JoinHandle>` + `.take()` + `join`; break the worker loop on `recv` `Err`. Removes the `sleep` hack; makes tests deterministic (`drop(pool)` waits for all jobs).
- **Layer 3** — bounded queue / backpressure via `sync_channel`.
- **Layer 4** — swap `std::mpsc` for `crossbeam-channel` (clonable receiver → drop the `Mutex`; `select!`).

---
