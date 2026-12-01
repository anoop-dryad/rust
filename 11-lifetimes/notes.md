# 11 — Lifetimes

> Layer 11. Status: **DONE** (what lifetimes are, function annotations, struct annotations).
> Scary reputation, but you'd been USING them all along (every &str return in textstat
> had an inferred lifetime). This layer just NAMES what the compiler was already doing.

---

## TL;DR

- A lifetime answers: "how long is this reference valid?" It's a **relationship**
  (this ref must live no longer than what it points to), NOT a duration.
- You CAN'T change how long things live by annotating; you describe constraints so
  the compiler can VERIFY them (or you restructure the code).
- The compiler INFERS lifetimes almost always (elision) — you rarely write `'a`.
- Write `'a` on a FUNCTION when: multiple input refs + a returned ref (ambiguous
  which input the output borrows from).
- Write `'a` on a STRUCT when: it holds a reference field (the struct can't outlive
  what it borrows).
- Owned fields (String, Vec) → NO lifetimes, self-contained. Borrowed fields (&str)
  → need `<'a>`, can't outlive the source. Prefer owned unless you need zero-copy.

=====================================================================
# CHECK 1 — What lifetimes are
=====================================================================

A lifetime = the span a reference is guaranteed to point at something still alive.
The borrow checker uses lifetimes to reject use-after-free:

```rust
let r;
{
    let x = 10;
    r = &x;            // r borrows x
}                      // x dropped here
println!("{r}");       // ERROR[E0597]: `x` does not live long enough
```
The compiler traces: x born -> r borrows it -> x dies -> r still used -> REJECT.
`r` would dangle. Fix: make x live long enough (declare it before the block):
```rust
let x = 10;
let r = &x;            // both live equally long now
println!("{r}");       // ok
```

**Relationship, not duration:** annotations describe "this ref lives no longer than
that one" — they don't SET or EXTEND lifetimes. You can't annotate your way to a
longer-lived value; you restructure so the real lifespans satisfy the constraint.

**Elision** (why you rarely annotate): the compiler auto-infers in common cases.
`fn first_word(s: &str) -> &str` needs NO annotation — one input ref, so the output
clearly borrows from it. (textstat::first_word relied on this.)

=====================================================================
# CHECK 2 — Lifetimes in functions
=====================================================================

The one case you MUST annotate: multiple input refs + a returned ref.
```rust
fn longest(x: &str, y: &str) -> &str {   // ERROR[E0106]: missing lifetime specifier
    if x.len() > y.len() { x } else { y } // output borrows x OR y — compiler can't tell which
}
```
Fix — annotate the relationship:
```rust
fn longest<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() > y.len() { x } else { y }
}
```
Syntax decoded:
- `<'a>` — declares a lifetime parameter (like `<T>` for types); `'` marks a lifetime.
- `x: &'a str`, `y: &'a str` — both inputs have lifetime 'a.
- `-> &'a str` — the output has lifetime 'a too.
MEANS: "the returned ref is valid as long as the SHORTER of x and y." Same `'a` ties
them together. It does NOT change behavior — it describes the constraint so the
compiler can verify it at call sites.

The annotation ENABLES call-site checks:
```rust
let result;
let x = String::from("long");
{
    let y = String::from("short");
    result = longest(&x, &y);   // result tied to x AND y
}                               // y dies
println!("{result}");           // ERROR[E0597] — result might borrow y, which is gone
```
Without `'a`, the compiler couldn't have deduced result was tied to y.

## Elision rules (auto-applied — why you rarely write 'a)
1. Each input ref gets its own lifetime.
2. ONE input lifetime -> output gets that same one. (why first_word needs none)
3. If there's &self / &mut self -> output gets self's lifetime. (why methods need none)
longest fails rule 2 (two inputs) and has no self (rule 3) -> you must annotate.

**Pattern to recognize:** multiple input references + a returned reference -> you
probably need `'a`.

=====================================================================
# CHECK 3 — Lifetimes in structs
=====================================================================

A struct holding a REFERENCE needs a lifetime annotation:
```rust
struct Excerpt { text: &str }        // ERROR[E0106]: missing lifetime specifier
struct Excerpt<'a> { text: &'a str } // ok
```
- `Excerpt<'a>` — the struct is parameterized by lifetime 'a.
- `text: &'a str` — the field is a ref valid for 'a.
- MEANS: an `Excerpt<'a>` CANNOT OUTLIVE the &str it borrows. The compiler enforces
  the struct is destroyed before (or when) the borrowed data is.

```rust
let owner = String::from("Anoop");
let p = Excerpt { text: &owner };    // p borrows owner
// if owner dies before p is used -> E0597: owner does not live long enough
```
(A string LITERAL like "Anoop" is `'static` — lives the whole program — so borrowing
it never triggers the constraint. Borrow a String to actually see it bite.)

## Owned vs borrowed fields — the tradeoff
- **Owned** (String, Vec): NO lifetimes, struct is self-contained, can live/return
  anywhere. Costs a copy/allocation.
- **Borrowed** (&str, &[T]): needs `<'a>`, struct can't outlive its source, zero-copy.
Prefer OWNED unless you specifically need zero-copy and can guarantee the struct
won't outlive the borrowed data (e.g. a short-lived parser over its input).

## The textstat connection (the real payoff)
TextStats stores OWNED String + HashMap<String, usize> -> NO lifetime annotation, and
`analyze` can RETURN it freely (it owns its data, borrows nothing). Had it stored
&str fields, it'd be TextStats<'a>, tied to the text's lifetime, and couldn't escape
`analyze` (the text is local there). The "store owned data" choice avoided lifetime
complexity entirely — a good call made before even learning lifetimes.

---

## Sticking points (my doubts -> corrections)

- **`let r = 5; r = &x;`** failed on TYPES (i32 vs &i32), not lifetimes. The compiler
  checks types FIRST, lifetimes SECOND. Use `let r;` (no value) so r's type is
  inferred as a reference — THEN the lifetime error can surface.
- **lifetime = duration?** No — a RELATIONSHIP ("no longer than"). Annotations don't
  change lifespans; they describe constraints. Fix dangling refs by restructuring
  (make the value live longer), not by annotating.
- **struct and field "same lifetime"** — more precisely: the struct can't OUTLIVE the
  borrow (it can be shorter-lived, never longer).
- **string literals are `'static`** — they hide the constraint; borrow a String to
  see the lifetime actually enforced.

---

## Tooling learned
```
cargo run -p lifetimes --bin lifetimes
cargo run -p lifetimes --bin func_lifetimes
cargo run -p lifetimes --bin struct_lifetimes
```
- error[E0597] = "does not live long enough" (a ref outlives what it points to).
- error[E0106] = "missing lifetime specifier" (a fn/struct needs you to write 'a).
- The compiler annotates these errors with "declared here / dropped here / borrow
  later used here" — read the timeline it draws.

---

## Reference (unverified this session - no live search)
- Book 10.3 Validating References with Lifetimes:
  https://doc.rust-lang.org/book/ch10-03-lifetime-syntax.html
If it 404s: start at https://doc.rust-lang.org/book/ and navigate to Ch. 10.3.

---

## 2-minute self-quiz
1. What question does a lifetime answer? Relationship or duration?
2. What bug do lifetimes prevent? (what error do you see?)
3. Why does `longest(x,y)->&str` need 'a but `first_word(s)->&str` doesn't?
4. What does `<'a>` on x, y, and the return SAY? Does it change behavior?
5. The pattern that signals "I need a lifetime annotation"?
6. Why does a struct holding a &str need `<'a>`?
7. Owned vs borrowed struct fields — the tradeoff?
8. Why did textstat's TextStats NOT need a lifetime annotation?
