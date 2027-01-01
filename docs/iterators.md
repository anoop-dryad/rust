# Rust iterators — reference with examples

Companion docs: [`rust-conversions.md`](rust-conversions.md) · [`rust-daily-katas.md`](rust-daily-katas.md).
Every example was compiled and run with Rust 1.97 (2027-01-01); `// →` shows the real output. Paste blocks into `fn main() { … }` on play.rust-lang.org. Std docs: https://doc.rust-lang.org/std/iter/trait.Iterator.html (all methods), https://doc.rust-lang.org/std/primitive.slice.html (slice methods), Rust Book ch. 13.2 https://doc.rust-lang.org/book/ch13-02-iterators.html.

---

## 0. The mental model

```
source ──▶ adapter ──▶ adapter ──▶ consumer
v.iter()   .filter(…)  .map(…)     .collect()
           └──── lazy: nothing happens yet ────┘  └ drives the whole chain, one item at a time
```

- **Adapters** (`map`, `filter`, `zip`, …) are **lazy**: they return a new iterator and do no work.
- **Consumers** (`collect`, `sum`, `any`, `find`, …) **drive** the chain: they pull items one by one through every adapter.
- Items flow **one at a time** through the whole chain — not "filter everything, then map everything". So `find` stops the entire chain at the first match.
- The compiler warns if you build a chain and never consume it: *"iterators are lazy and do nothing unless consumed"*.
- People also call the chain style **iterator combinators**.

**Python contrast:** Rust iterators behave like Python **generators** (lazy, single pass), not lists. `map`/`filter` chains ≈ generator expressions; `collect()` ≈ `list(…)`/`dict(…)`. The big difference: they compile to the same machine code as a hand-written loop (zero-cost), and the types are checked.

---

## 1. Creating iterators

### 1.1 `iter`, `iter_mut`, `into_iter` — borrow, borrow mutably, or consume

```rust
let v = vec![String::from("a"), String::from("b")];
for s in v.iter() { let _: &String = s; }   // borrows: items are &String, v still usable

let mut nums = vec![1, 2, 3];
for n in nums.iter_mut() { *n *= 10; }       // mutable borrow: change in place
println!("{nums:?}");                        // → [10, 20, 30]

let moved: Vec<String> = v.into_iter().map(|s| s + "!").collect(); // consumes v
println!("{moved:?}");                       // → ["a!", "b!"]
// v is gone here (moved)
```

| Call | Yields | `for` loop equivalent | Afterwards |
|---|---|---|---|
| `v.iter()` | `&T` | `for x in &v` | `v` still usable |
| `v.iter_mut()` | `&mut T` | `for x in &mut v` | `v` changed |
| `v.into_iter()` | `T` | `for x in v` | `v` moved (gone) |

### 1.2 Ranges and text

```rust
println!("{:?}", (0..3).collect::<Vec<_>>());            // → [0, 1, 2]
println!("{:?}", (0..=3).rev().collect::<Vec<_>>());     // → [3, 2, 1, 0]
println!("{:?}", (0..10).step_by(3).collect::<Vec<_>>()); // → [0, 3, 6, 9]

println!("{:?}", "a,b,,c".split(',').collect::<Vec<_>>());        // → ["a", "b", "", "c"]
println!("{:?}", "  a  b ".split_whitespace().collect::<Vec<_>>()); // → ["a", "b"]
println!("{:?}", "l1\nl2\n".lines().collect::<Vec<_>>());         // → ["l1", "l2"]
println!("{:?}", "hé".char_indices().collect::<Vec<_>>());        // → [(0, 'h'), (1, 'é')]   (byte offsets)
```

### 1.3 Maps

```rust
use std::collections::HashMap;
let m = HashMap::from([("a", 1)]);
for (k, val) in &m { println!("{k}={val}"); }  // → a=1
// also: m.keys(), m.values(), m.values_mut(), m.into_iter()
```
HashMap iteration order is random — sort if order matters.

### 1.4 Slice views: `windows`, `chunks`, `chunk_by`

```rust
println!("{:?}", [1, 2, 3, 4].windows(2).collect::<Vec<_>>());   // → [[1, 2], [2, 3], [3, 4]]   overlapping
println!("{:?}", [1, 2, 3, 4, 5].chunks(2).collect::<Vec<_>>()); // → [[1, 2], [3, 4], [5]]      non-overlapping
println!("{:?}", [1, 1, 2, 3, 3].chunk_by(|a, b| a == b).collect::<Vec<_>>()); // → [[1, 1], [2], [3, 3]]
```
These are **slice** methods (on `&[T]` / `Vec`), not iterator methods. Python: `itertools.pairwise` (≈ `windows(2)`), `itertools.groupby` (≈ `chunk_by`).

### 1.5 Building your own sequences

```rust
use std::iter;
println!("{:?}", iter::once(1).chain(iter::repeat(0).take(2)).collect::<Vec<_>>()); // → [1, 0, 0]

let mut c = 0;
println!("{:?}", iter::from_fn(|| { c += 1; (c <= 3).then_some(c) }).collect::<Vec<_>>()); // → [1, 2, 3]

println!("{:?}", iter::successors(Some(1), |n| (*n < 50).then(|| n * 3)).collect::<Vec<_>>()); // → [1, 3, 9, 27, 81]
```
- `from_fn`: the closure returns `Some(item)` to continue, `None` to stop — Python's generator with `yield`.
- `successors`: each item computed from the previous one.
- For anything bigger, implement `Iterator` on a struct (kata 18): `impl Iterator for X { type Item = …; fn next(&mut self) -> Option<Self::Item> { … } }`.

---

## 2. Adapters (lazy)

### 2.1 `map`, `filter`, `filter_map`

```rust
let r = [1.5, -2.0, 3.0];
println!("{:?}", r.iter().map(|x| x * 2.0).collect::<Vec<_>>());            // → [3.0, -4.0, 6.0]
println!("{:?}", r.iter().filter(|x| **x > 0.0).collect::<Vec<_>>());       // → [1.5, 3.0]   (items are &&f64 inside filter)
println!("{:?}", r.iter().copied().filter(|x| *x > 0.0).collect::<Vec<_>>()); // → [1.5, 3.0]  copied() first: simpler

println!("{:?}", ["1", "x", "3"].iter().filter_map(|s| s.parse::<i32>().ok()).collect::<Vec<_>>()); // → [1, 3]
```
- `filter`'s closure gets a **reference to the item**. On `iter()` the item is already `&T`, so the closure sees `&&T` → `**x`. Use `.copied()` (for `Copy` types) before `filter` to avoid the double star.
- `filter_map` = map to `Option`, keep the `Some`s — the idiom for "parse what you can, skip the rest".
- Python: `[x * 2 for x in r]`, `[x for x in r if x > 0]`.

### 2.2 `flat_map`, `flatten`

```rust
println!("{:?}", ["ab", "cd"].iter().flat_map(|s| s.chars()).collect::<String>()); // → "abcd"
println!("{:?}", vec![vec![1, 2], vec![3]].into_iter().flatten().collect::<Vec<_>>()); // → [1, 2, 3]
println!("{:?}", vec![Some(1), None, Some(3)].into_iter().flatten().collect::<Vec<_>>()); // → [1, 3]   (Option is iterable: None = empty)
```
Python: `[c for s in words for c in s]`.

### 2.3 `enumerate`, `zip`, `chain`

```rust
for (i, x) in ["a", "b"].iter().enumerate() { print!("{i}:{x} "); }   // → 0:a 1:b
println!("{:?}", [1, 2, 3].iter().zip(["a", "b"]).collect::<Vec<_>>()); // → [(1, "a"), (2, "b")]   stops at the shorter
println!("{:?}", [1, 2].iter().chain(&[3]).collect::<Vec<_>>());        // → [1, 2, 3]
```

### 2.4 `take`, `skip`, `take_while`, `skip_while`, `map_while`

```rust
println!("{:?}", (1..10).take(3).collect::<Vec<_>>());  // → [1, 2, 3]
println!("{:?}", (1..5).skip(2).collect::<Vec<_>>());   // → [3, 4]
println!("{:?}", [1, 2, 5, 1].iter().take_while(|x| **x < 3).collect::<Vec<_>>()); // → [1, 2]   stops at 5, never sees the last 1
println!("{:?}", [1, 2, 5, 1].iter().skip_while(|x| **x < 3).collect::<Vec<_>>()); // → [5, 1]   the last 1 is kept
println!("{:?}", ["1", "2", "x", "4"].iter().map_while(|s| s.parse::<i32>().ok()).collect::<Vec<_>>()); // → [1, 2]
```
`take_while`/`skip_while` look at the **start** only — unlike `filter`, they don't examine every item.

### 2.5 `rev`, `peekable`, `scan`, `inspect`, `copied`/`cloned`

```rust
println!("{:?}", "abc".chars().rev().collect::<String>()); // → "cba"

let mut it = [1, 2, 3].iter().peekable();
while let Some(x) = it.next() {
    if let Some(nx) = it.peek() { print!("{x}->{nx} "); }  // → 1->2 2->3
}

// next_if: consume only while a condition holds (tokenizers)
let mut digits = "12+3".chars().peekable();
let mut n = String::new();
while let Some(d) = digits.next_if(|c| c.is_ascii_digit()) { n.push(d); }
println!("{n} rest={:?}", digits.collect::<String>()); // → 12 rest="+3"

println!("{:?}", [1, 2, 3, 4].iter().scan(0, |acc, x| { *acc += x; Some(*acc) }).collect::<Vec<_>>()); // → [1, 3, 6, 10]   running total

let s: i32 = [1, 2].iter().inspect(|x| print!("saw {x} ")).sum(); // → saw 1 saw 2
println!("sum {s}");                                              // → sum 3

let strs = vec![String::from("x")];
let cl: Vec<String> = strs.iter().cloned().collect(); // &String → String (clones each)
```
- `scan` = Python's `itertools.accumulate`; the state is passed as `&mut`.
- `inspect` is for debugging a chain without changing it.
- `copied()` for `Copy` types (numbers, chars); `cloned()` for `Clone` types (String).

---

## 3. Consumers (eager)

### 3.1 `collect`, `sum`, `product`, `count`

```rust
let total: i32 = [1, 2, 3].iter().sum();  // → 6     (needs the result type)
let prod: i64 = (1..=5).product();        // → 120
let avg = [2.0, 4.0].iter().sum::<f64>() / 2.0; // → 3   (turbofish instead of a variable type)
println!("{}", [1, 2, 3].iter().filter(|x| **x > 1).count()); // → 2
```
`collect` — see `rust-conversions.md` §5: the target type decides (Vec, HashMap, HashSet, String, `Result<Vec<_>,_>`, …).

### 3.2 `min`, `max` — and the float trap

```rust
println!("{:?} {:?}", [3, 1, 2].iter().min(), [3, 1, 2].iter().max()); // → Some(1) Some(3)
println!("{:?}", Vec::<i32>::new().iter().max());                      // → None  (empty → None, never a panic)

let fs: [f64; 3] = [2.5, 9.1, -1.0];
// fs.iter().max()  ← does NOT compile: f64 isn't Ord (NaN has no order)
println!("{:?}", fs.iter().copied().max_by(|a, b| a.total_cmp(b)));  // → Some(9.1)
println!("{}", fs.iter().copied().fold(f64::NEG_INFINITY, f64::max)); // → 9.1

println!("{:?}", ["bb", "a", "ccc"].iter().max_by_key(|s| s.len())); // → Some("ccc")
println!("{:?}", ["bb", "a", "ccc"].iter().min_by_key(|s| s.len())); // → Some("a")
```
**Gotcha found while writing this:** with an *untyped* literal (`let fs = [2.5, 9.1]`) `a.total_cmp(b)` fails with "no method named `total_cmp` found for `&{float}`" — the compiler hasn't decided `f32` vs `f64` yet. Give the type (`[f64; 3]` or `2.5f64`).

### 3.3 `any`, `all`, `find`, `position`, `find_map`

```rust
println!("{} {}", [1, 2, 3].iter().any(|x| *x > 2), [1, 2, 3].iter().all(|x| *x > 0)); // → true true
println!("{:?}", [1, 5, 7].iter().find(|x| **x > 4));     // → Some(5)   the item
println!("{:?}", [1, 5, 7].iter().position(|x| *x > 4));  // → Some(1)   its index
println!("{:?}", ["a", "7", "9"].iter().find_map(|s| s.parse::<i32>().ok())); // → Some(7)   first successful map
```
All of these **short-circuit**: they stop at the first decisive item. `all` on an empty iterator is `true`, `any` is `false` (same as Python).
Python: `any(…)`, `all(…)`, `next((x for x in … if …), None)`.

### 3.4 `fold`, `reduce`, `try_fold`

```rust
let csv = [1, 2, 3].iter().fold(String::new(), |acc, x| {
    if acc.is_empty() { x.to_string() } else { format!("{acc},{x}") }
});
println!("{csv}"); // → 1,2,3

println!("{:?} {:?}", (1..=4).reduce(|a, b| a * b), (1..1).reduce(|a, b| a * b)); // → Some(24) None

let r: Result<i32, String> = ["1", "2", "x"].iter().try_fold(0, |acc, s| {
    s.parse::<i32>().map(|n| acc + n).map_err(|_| format!("bad {s}"))
});
println!("{r:?}"); // → Err("bad x")   stops at the first error
```
- `fold(init, f)` = `functools.reduce(f, xs, init)`; `reduce` has no start value, so it returns `Option` (empty → `None`).
- Prefer `sum`, `join`, `collect` when they fit — `fold` is for the cases they don't cover.

### 3.5 `partition`, `unzip`, `last`, `nth`, `for_each`

```rust
let (even, odd): (Vec<i32>, Vec<i32>) = (1..=6).partition(|n| n % 2 == 0);
println!("{even:?} {odd:?}"); // → [2, 4, 6] [1, 3, 5]

let (ids, vals): (Vec<u32>, Vec<f64>) = vec![(1, 2.5), (2, 3.0)].into_iter().unzip();
println!("{ids:?} {vals:?}"); // → [1, 2] [2.5, 3.0]

println!("{:?} {:?}", [1, 2, 3].iter().last(), [1, 2, 3].iter().nth(1)); // → Some(3) Some(2)
[1, 2].iter().for_each(|x| print!("{x} ")); // → 1 2
```
A plain `for` loop is usually clearer than `for_each`; use `for_each` at the end of a long chain.

---

## 4. Related methods that are *not* on iterators

```rust
let words: Vec<String> = ["a", "b"].iter().map(|s| s.to_uppercase()).collect();
println!("{}", words.join("-")); // → A-B   (join is a slice method)

let mut serials = vec!["b", "a", "b", "c", "a"];
serials.sort_unstable();
serials.dedup();                 // removes CONSECUTIVE duplicates → sort first
println!("{serials:?}");         // → ["a", "b", "c"]

let mut people = vec![("x", 30), ("y", 25)];
people.sort_by_key(|p| p.1);
println!("{people:?}");          // → [("y", 25), ("x", 30)]
people.sort_by_key(|p| std::cmp::Reverse(p.1));
println!("{people:?}");          // → [("x", 30), ("y", 25)]   descending

let mut f: Vec<f64> = vec![2.5, -1.0, 9.1];
f.sort_by(|a, b| a.total_cmp(b)); // floats: sort_by + total_cmp (sort() needs Ord)
println!("{f:?}");               // → [-1.0, 2.5, 9.1]

use std::collections::HashMap;
let mut counts: HashMap<&str, i32> = HashMap::new();
for w in "a b a".split_whitespace() { *counts.entry(w).or_insert(0) += 1; }
println!("{}", counts["a"]);     // → 2   (the counting idiom; Python: collections.Counter)
```
- Sorting is **in place** on `Vec`/slices (`sort`, `sort_unstable`, `sort_by`, `sort_by_key`) — there's no `sorted()` iterator in std. Python: `list.sort()` (in place) vs `sorted()` (new list).
- `sort_unstable` is faster and fine unless equal items must keep their order.

---

## 5. Python → Rust quick map

| Python | Rust |
|---|---|
| `[f(x) for x in xs]` | `xs.iter().map(f).collect::<Vec<_>>()` |
| `[x for x in xs if p(x)]` | `xs.iter().filter(p).collect()` |
| `{k: v for …}` | `.map(|x| (k, v)).collect::<HashMap<_, _>>()` |
| `sum(xs)`, `len([…])` | `.sum()`, `.count()` |
| `any`, `all` | `.any(p)`, `.all(p)` |
| `next((x for x in xs if p(x)), None)` | `.find(p)` |
| `enumerate`, `zip`, `reversed` | `.enumerate()`, `.zip()`, `.rev()` |
| `itertools.chain` | `.chain()` |
| `itertools.takewhile` / `dropwhile` | `.take_while()` / `.skip_while()` |
| `itertools.accumulate` | `.scan()` |
| `itertools.pairwise` | `slice.windows(2)` |
| `itertools.groupby` | `slice.chunk_by()` |
| `functools.reduce` | `.fold()` / `.reduce()` |
| `max(xs, key=f)` | `.max_by_key(f)` |
| `sorted(xs)` | `let mut v = xs.to_vec(); v.sort();` |
| `",".join(xs)` | `xs.join(",")` |
| `collections.Counter` | `HashMap` + `entry().or_insert(0)` |

---

## 6. Common mistakes

1. **No consumer** — `v.iter().map(|x| println!("{x}"));` does nothing (compiler warning). Use a `for` loop for side effects.
2. **`iter()` vs `into_iter()`** — `iter()` over `Vec<String>` gives `&String`; `into_iter()` moves the Strings out and the Vec is gone.
3. **`collect()` / `sum()` without a type** — "type annotations needed": annotate the variable or use `::<Vec<_>>`.
4. **`max()` / `sort()` on floats** — `f64` isn't `Ord`: use `max_by(|a, b| a.total_cmp(b))`, `sort_by(|a, b| a.total_cmp(b))` — and give float literals a type.
5. **`&&T` in `filter`** — `filter(|x| **x > 3)` on `iter()`, or `.copied()` first.
6. **`dedup` on unsorted data** — only neighbours are removed.
7. **Side effects in `map`** — keep `map` pure; lazy + side effects = confusing order/timing.
8. **Reusing a consumed iterator** — iterators are single-pass; create a new one (`v.iter()` again) or `collect` first.
9. **Chains that got too clever** — if a chain needs a comment to explain, a `for` loop is often the better Rust. Idiomatic ≠ longest chain.
