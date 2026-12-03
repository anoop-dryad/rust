# 12 — Smart Pointers (Box, Rc, RefCell)

> Layer 12. Status: **DONE** — the LAST core layer. Core roadmap complete.
> A smart pointer = a type that owns data AND adds a capability (String and
> Box<dyn Error> were smart pointers you'd already met).

---

## TL;DR

- **Box<T>** — put a value on the HEAP (fixed-size pointer on the stack). Main use:
  recursive types (breaks infinite SIZE), trait objects (Box<dyn Trait>).
- **Rc<T>** — Reference Counted: MULTIPLE owners of one value (single-threaded,
  read-only). Freed when the count hits 0. Rc::clone bumps a COUNTER (cheap), not
  a data copy.
- **RefCell<T>** — interior mutability: mutate through a SHARED (&) reference, even
  a non-mut value. Enforces borrow rules at RUNTIME (panics on violation), not
  compile time.
- **Rc<RefCell<T>>** — the combo: multiple owners who can all MUTATE shared data.

=====================================================================
# CHECK 1 — Box<T>
=====================================================================

```rust
let b = Box::new(5);   // 5 lives on the HEAP; b is a pointer to it on the stack
println!("{b}");        // 5 — Box auto-derefs
```
Pointless for a plain i32 (stack is faster). Box exists for:

**Recursive types (the classic use):**
```rust
enum List { Cons(i32, List), Nil }          // ERROR[E0072]: infinite SIZE
enum List { Cons(i32, Box<List>), Nil }     // ok — Box is a fixed-size pointer
let list = List::Cons(1, Box::new(List::Cons(2, Box::new(List::Nil))));
```
WHY it fails without Box: the compiler sizes every type at compile time. List
contains List contains List... -> infinite SIZE (a compile-time sizing problem,
NOT a runtime loop). A `Box<List>` is a POINTER = fixed 8 bytes (64-bit) regardless
of what it points at, so List becomes "i32 + 8-byte pointer" = finite. The CHAIN
can be arbitrarily long on the heap; the TYPE just needs a fixed size.

Other uses: trait objects (Box<dyn Error>, Box<dyn Trait>), occasionally large values.
Box OWNS its heap data -> freed automatically when the Box drops (no manual free).

Enum vs struct construction (tripped me up): enum = `List::Cons(1, ...)` (:: + variant),
struct = `Point { x: 1 }` (braces + fields). An enum value IS one variant.

=====================================================================
# CHECK 2 — Rc<T> (shared ownership)
=====================================================================

Ownership rule says ONE owner. Rc lets you have MANY — for when several parts need
to own the same data and it's freed only when the LAST owner is done.

```rust
use std::rc::Rc;
let a = Rc::new(String::from("data"));   // count = 1
let b = Rc::clone(&a);                    // count = 2 (another OWNER)
let c = Rc::clone(&a);                    // count = 3
Rc::strong_count(&a);                     // 3
// drops: count 3->2->1->0, String freed at 0
```
- **Rc::clone(&a)** creates another OWNER and INCREMENTS the count. No data copy —
  just a counter bump (cheap). Different from String::clone (deep copy) and from a
  `&` reference (a borrow: no ownership, lifetime-bound, doesn't keep data alive).
  An Rc clone is a co-owner: keeps data alive, no lifetime tie, lives independently.
- Data freed when the count hits 0.
- This IS Python's model (refcounting) — but opt-in, only where you need sharing.

Limitations: SINGLE-THREADED only (Arc is the thread-safe version), and gives
shared READ-ONLY access (mutation needs RefCell).

=====================================================================
# CHECK 3 — RefCell<T> (interior mutability)
=====================================================================

Lets you MUTATE through a shared (&) reference — even a non-mut value.
```rust
use std::cell::RefCell;
let name = RefCell::new(String::from("Anoop"));  // NOT mut
name.borrow_mut().push_str(" KS");                // mutate a method on the inner value
*name.borrow_mut() = String::from("New");         // or replace the whole value (* to assign)
println!("{}", name.borrow());                    // read
```
- `.borrow()` -> immutable handle (Ref), many allowed.
- `.borrow_mut()` -> mutable handle (RefMut), one at a time.

**THE defining feature: borrow rules enforced at RUNTIME, not compile time.**
```rust
let a = x.borrow_mut();
let b = x.borrow_mut();   // COMPILES, but PANICS at runtime: "RefCell already borrowed"
```
A normal &mut would be rejected by the compiler (E0499). RefCell compiles it and
PANICS when run. The "one mutable XOR many shared" rule still holds — just checked
at runtime. TRADE-OFF: flexibility (interior mutability) for loss of compile-time
safety (violations crash in production instead of failing the build). Use sparingly.

## Rc<RefCell<T>> — the combo (shared AND mutable)
```rust
let shared = Rc::new(RefCell::new(String::from("Anoop")));
let c1 = Rc::clone(&shared);
let c2 = Rc::clone(&shared);
*c1.borrow_mut() = String::from("Manasa");   // mutate via one owner
println!("{}", shared.borrow());             // "Manasa" — ANOTHER owner sees it
```
Rc = shared ownership; RefCell = shared mutability. Together: multiple owners who
can all read AND modify the same value. How you build shared mutable structures
(graphs, trees with modifiable nodes, shared state). Note: borrows are tracked on
the underlying RefCell regardless of which Rc clone you go through — two borrow_mut
via different clones still panic.

---

## Sticking points (my doubts -> corrections)

- **enum construction** — `List::Cons(1, ...)` (:: + variant), NOT `List { ... }`
  (that's struct syntax). An enum value is one variant.
- **"infinite loop"** — it's infinite SIZE (compile-time sizing), not a runtime loop.
- **pointer is "8 bits"** — 8 BYTES (64 bits) on 64-bit. bits vs bytes again.
- **Rc::clone "copies the reference"** — more precisely, creates another OWNER and
  bumps the count; it's a co-owner (keeps data alive, no lifetime tie), not a borrow.
- **RefCell borrow_mut name clash** — can resolve to the BorrowMut trait method;
  the fix for assignment is `*x.borrow_mut() = ...` (deref + assign). Fully-qualified
  `RefCell::borrow_mut(&x)` disambiguates if ever needed.

---

## Tooling learned
```
cargo run -p smart_pointers --bin boxes
cargo run -p smart_pointers --bin rc
cargo run -p smart_pointers --bin refcell
```
- error[E0072] = recursive type has infinite size (add Box).
- RefCell violations are RUNTIME panics ("already borrowed"), not compile errors.

---

## Reference (unverified this session - no live search)
- Book 15.1 Box: https://doc.rust-lang.org/book/ch15-01-box.html
- Book 15.4 Rc: https://doc.rust-lang.org/book/ch15-04-rc.html
- Book 15.5 RefCell / interior mutability: https://doc.rust-lang.org/book/ch15-05-interior-mutability.html
If any 404: start at https://doc.rust-lang.org/book/ and navigate to Ch. 15.

---

## 2-minute self-quiz
1. What does Box<T> do? Its main use case?
2. Why can't a recursive enum compile without Box? How does Box fix it?
3. What does Rc<T> allow? What does Rc::clone actually do?
4. When is Rc's data freed? Rc's two limitations?
5. What does RefCell let you do? Compile-time or runtime borrow checks?
6. What does Rc<RefCell<T>> give you that Rc alone doesn't?
