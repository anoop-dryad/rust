# Rust conversions — reference with examples

Companion docs: [`rust-iterators.md`](rust-iterators.md) · [`rust-daily-katas.md`](rust-daily-katas.md).
Every example was compiled and run with Rust 1.97 (2027-01-01); the `// →` comments show the real output. Paste any block into `fn main() { … }` on play.rust-lang.org. Std docs: https://doc.rust-lang.org/std/convert/ (the traits), plus the pages for `Option`, `Result`, `str`, `String`, primitive numbers.

**Python contrast:** Python converts implicitly (`int("42")`, `str(x)`, mixing ints and floats, truthiness). Rust never converts between types silently — every conversion is a visible call, and the ones that can fail return `Result`/`Option`.

---

## 1. The conversion traits — the mental model

| Trait | Meaning | Can fail? |
|---|---|---|
| `From<T>` / `Into<U>` | lossless, obvious conversion | no |
| `TryFrom<T>` / `TryInto<U>` | conversion that can fail | yes → `Result` |
| `FromStr` | parse from text (`.parse()`) | yes → `Result` |
| `Display` | human-readable text (`.to_string()`, `{}`) | — |
| `AsRef<T>` | cheap reference view | no |
| `Deref` | automatic `&Wrapper` → `&Inner` | no |
| `ToOwned` | borrowed → owned | no |
| `Borrow<T>` | like `AsRef`, with equal hashing/ordering | no |

**Rule of thumb:** `From` when it can't fail, `TryFrom` when it can, `as` only for numbers when you accept truncation/wrapping.

### 1.1 `From` / `Into` — implement one, get both

```rust
#[derive(Debug)]
struct Celsius(f64);
#[derive(Debug)]
struct Fahrenheit(f64);

impl From<Celsius> for Fahrenheit {
    fn from(c: Celsius) -> Self { Fahrenheit(c.0 * 9.0 / 5.0 + 32.0) }
}

let f: Fahrenheit = Celsius(100.0).into();     // Into comes for free
println!("{:?}", f);                           // → Fahrenheit(212.0)
println!("{:?}", Fahrenheit::from(Celsius(0.0))); // → Fahrenheit(32.0)
```
- Implement **`From`**, never `Into` directly — the standard library derives `Into` from it.
- `.into()` needs the target type known (a type annotation or a function parameter).

### 1.2 `TryFrom` / `TryInto` — conversions that can fail

```rust
#[derive(Debug)]
struct Port(u16);

impl TryFrom<i64> for Port {
    type Error = String;
    fn try_from(n: i64) -> Result<Self, Self::Error> {
        u16::try_from(n).map(Port).map_err(|_| format!("{n} is not a valid port"))
    }
}

println!("{:?}", Port::try_from(8080));   // → Ok(Port(8080))
println!("{:?}", Port::try_from(70000));  // → Err("70000 is not a valid port")
let p: Result<Port, _> = 443i64.try_into();
println!("{p:?}");                        // → Ok(Port(443))
```
`.map(Port)` — a tuple struct's name is a function `u16 -> Port`.

### 1.3 `FromStr` + `Display` — parse and print your own types

```rust
#[derive(Debug)]
struct Eui([u8; 8]);

impl std::str::FromStr for Eui {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.len() != 16 {
            return Err(format!("expected 16 hex chars, got {}", s.len()));
        }
        let bytes: Vec<u8> = (0..16).step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        Ok(Eui(bytes.try_into().unwrap()))
    }
}

impl std::fmt::Display for Eui {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for b in self.0 { write!(f, "{b:02x}")?; }
        Ok(())
    }
}

let e: Eui = "70b3d57ed0001234".parse().unwrap();
println!("{e:?} -> {e}");          // → Eui([112, 179, 213, 126, 208, 0, 18, 52]) -> 70b3d57ed0001234
println!("{:?}", "70b3".parse::<Eui>()); // → Err("expected 16 hex chars, got 4")
```
- Implementing `FromStr` gives you `.parse::<Eui>()`; implementing `Display` gives you `{}` and `.to_string()`.
- Python: `__init__` from a string / `__str__`.

### 1.4 `?` uses `From` to convert errors

```rust
use std::num::ParseIntError;

#[derive(Debug)]
enum AppError { BadNumber(ParseIntError) }

impl From<ParseIntError> for AppError {
    fn from(e: ParseIntError) -> Self { AppError::BadNumber(e) }
}

fn parse_limit(s: &str) -> Result<i64, AppError> {
    let n: i64 = s.parse()?;   // ParseIntError → AppError automatically
    Ok(n)
}

println!("{:?}", parse_limit("50"));    // → Ok(50)
println!("{:?}", parse_limit("fifty")); // → Err(BadNumber(ParseIntError { kind: InvalidDigit }))
```
This is why `AppError` in telemetry-api has `From<sqlx::Error>`: `?` on a sqlx call converts for you.

### 1.5 `AsRef`, `Deref`, `ToOwned`, `Borrow`

```rust
fn greet(name: impl AsRef<str>) -> String { format!("hi {}", name.as_ref()) }
println!("{}", greet("anoop"));                  // → hi anoop   (&str)
println!("{}", greet(String::from("anoop")));    // → hi anoop   (String)

fn takes_str(s: &str) -> usize { s.len() }
let owned = String::from("hello");
println!("{}", takes_str(&owned));   // → 5   &String → &str via Deref (automatic)

fn takes_slice(s: &[i32]) -> i32 { s.iter().sum() }
let v = vec![1, 2, 3];
println!("{}", takes_slice(&v));     // → 6   &Vec<i32> → &[i32] via Deref

let b: Box<String> = Box::new("boxed".into());
println!("{}", b.len());             // → 5   method calls auto-deref through Box

let s: &str = "x";
let o: String = s.to_owned();        // ToOwned: &str → String
let ov: Vec<i32> = [1, 2][..].to_owned(); // &[T] → Vec<T>

use std::collections::HashMap;
let mut m: HashMap<String, i32> = HashMap::new();
m.insert("port".to_string(), 3000);
println!("{:?}", m.get("port"));     // → Some(3000)   Borrow: look up a String key with a &str
```
- **Idiom:** take `&str` / `&[T]` in function parameters (not `&String` / `&Vec<T>`) — callers with either can pass them.
- `impl AsRef<str>` when you want to accept owned *and* borrowed values without the caller writing `&`.

---

## 2. Numbers

```rust
let small: i32 = 7;
let big: i64 = i64::from(small);  // lossless widening → 7
let big2: i64 = small.into();     // same → 7

println!("{:?}", u8::try_from(255i32));  // → Ok(255)
println!("{:?}", u8::try_from(300i32));  // → Err(TryFromIntError(PosOverflow))
println!("{}", u32::try_from(-1i64).is_err()); // → true

// `as` never fails — it truncates, wraps or saturates:
println!("{}", 300i32 as u8);     // → 44           (wraps: 300 - 256)
println!("{}", -1i32 as u32);     // → 4294967295   (reinterprets the bits)
println!("{}", 3.99f64 as i32);   // → 3            (truncates toward zero)
println!("{}", 1e20f64 as i32);   // → 2147483647   (float → int saturates)
println!("{}", f64::NAN as i32);  // → 0
println!("{}", -5.0f64 as u8);    // → 0            (saturates at the minimum)

println!("{}", 2.5f64.round() as i64); // → 3   (round() rounds half away from zero)
println!("{}", f64::from(7i32) / 2.0); // → 3.5 (lossless for ≤ 32-bit ints)

let limit: i64 = 50;
let idx = usize::try_from(limit).unwrap(); // SQL i64 → index usize → 50

println!("{:?}", 10u64.checked_sub(20));   // → None
println!("{}", 10u64.saturating_sub(20));  // → 0
println!("{}", 250u8.wrapping_add(10));    // → 4

println!("{}", (9_007_199_254_740_993i64 as f64) as i64); // → 9007199254740992  (f64 loses precision above 2^53)
```

| From → To | Use |
|---|---|
| smaller int → larger int | `i64::from(x)` / `.into()` |
| larger → smaller, signed ↔ unsigned | `u8::try_from(x)?` |
| int → float | `f64::from(x)` (≤ 32-bit), `x as f64` (64-bit: may lose precision) |
| float → int | `x.round() as i64` (know that `as` saturates) |
| overflow-aware math | `checked_*` (→ `Option`), `saturating_*`, `wrapping_*` |

Clippy pedantic warns on risky casts: `cast_possible_truncation`, `cast_sign_loss`, `cast_lossless`.

---

## 3. Text, bytes and chars

```rust
// &str → String (four equivalent ways)
let a: String = "a".to_owned();
let b: String = "b".to_string();
let c: String = String::from("c");
let d: String = "d".into();

// String → &str
let s = String::from("hello");
let r: &str = &s;          // deref coercion
let r2: &str = s.as_str(); // explicit

// String → shared/boxed str (what auth-server's issuer uses)
use std::sync::Arc;
let bx: Box<str> = String::from("boxed").into_boxed_str();
let ar: Arc<str> = Arc::from("shared");

// text → number (FromStr)
println!("{:?}", "42".parse::<i32>());        // → Ok(42)
println!("{:?}", " 42".parse::<i32>());       // → Err(ParseIntError { kind: InvalidDigit })  — no auto-trim!
println!("{:?}", " 42 ".trim().parse::<u8>()); // → Ok(42)
println!("{:?}", "3.5".parse::<f64>());       // → Ok(3.5)

// number → text
println!("{}", 42.to_string());         // → 42
println!("{}", format!("{:02x}", 11u8)); // → 0b   (hex, zero-padded to 2)
println!("{}", format!("{:.2}", 3.14159)); // → 3.14

// &str/String → bytes
println!("{:?}", "hé".as_bytes());              // → [104, 195, 169]  ('é' is 2 bytes in UTF-8)
println!("{:?}", String::from("hi").into_bytes()); // → [104, 105]

// bytes → text
println!("{:?}", String::from_utf8(vec![104, 105]));       // → Ok("hi")
println!("{}", String::from_utf8(vec![0xff]).is_err());    // → true  (not valid UTF-8)
println!("{}", String::from_utf8_lossy(&[104, 0xff]));     // → h�    (Cow<str>, replaces invalid bytes)
println!("{:?}", std::str::from_utf8(&[104, 105]));        // → Ok("hi")  (&str, no allocation)

// chars
println!("{} {}", "héllo".len(), "héllo".chars().count()); // → 6 5   (len = BYTES)
println!("{:?}", "hé".chars().collect::<Vec<char>>());     // → ['h', 'é']
println!("{}", ['r', 'u', 's', 't'].iter().collect::<String>()); // → rust
println!("{}", 'x'.to_string());                           // → x
println!("{:?}", '7'.to_digit(10));                        // → Some(7)

// hex pair → byte
println!("{:?}", u8::from_str_radix("b3", 16)); // → Ok(179)

// many → one
println!("{}", ["a", "b", "c"].join(","));  // → a,b,c
println!("{}", ["a", "b"].concat());        // → ab
```
- **`len()` counts bytes, not characters**; slicing `&s[i..j]` panics if it cuts a multi-byte character. Python's `len(str)` counts characters.
- `parse` doesn't trim whitespace — trim first.

---

## 4. `Option` and `Result`

```rust
let none: Option<i32> = None;

// Option → Result
println!("{:?}", Some(1).ok_or("missing"));  // → Ok(1)
println!("{:?}", none.ok_or("missing"));     // → Err("missing")
println!("{:?}", none.ok_or_else(|| format!("missing {}", "port"))); // → Err("missing port")  (lazy: only builds the String if needed)

// Result → Option
let ok: Result<i32, String> = Ok(1);
let err: Result<i32, String> = Err("bad".into());
println!("{:?} {:?} {:?}", ok.clone().ok(), err.clone().ok(), err.clone().err()); // → Some(1) None Some("bad")

// transform value / error
println!("{:?}", Some(2).map(|x| x * 10));        // → Some(20)
println!("{:?}", err.clone().map_err(|e| e.len())); // → Err(3)

// chain a fallible step
println!("{:?}", Some("5").and_then(|s| s.parse::<i32>().ok())); // → Some(5)

// defaults
println!("{}", none.unwrap_or(3000));          // → 3000
println!("{}", none.unwrap_or_else(|| 1 + 1)); // → 2   (lazy)
println!("{}", none.unwrap_or_default());      // → 0   (Default for i32)

// borrow the inside without moving it
let name: Option<String> = Some("anoop".into());
let r1: Option<&String> = name.as_ref();  // → Some("anoop")
let r2: Option<&str> = name.as_deref();   // → Some("anoop")   (also derefs String → str)
// `name` is still usable here

// keep only if / test without unwrapping
println!("{:?} {:?}", Some(3).filter(|x| *x > 5), Some(7).filter(|x| *x > 5)); // → None Some(7)
println!("{}", Some(5).is_some_and(|x| x > 3));           // → true
println!("{}", ok.as_ref().is_ok_and(|x| *x > 3));        // → false

// swap layers: Option<Result> ↔ Result<Option>
let port: Option<&str> = Some("8080");
let parsed: Result<Option<u16>, _> = port.map(|s| s.parse::<u16>()).transpose();
println!("{parsed:?}");  // → Ok(Some(8080))   — "optional, but if present it must be valid"

// flatten / copy / clone
println!("{:?}", Some(Some(1)).flatten());               // → Some(1)
let x = 5;
println!("{:?}", Some(&x).copied());                     // → Some(5)
println!("{:?}", Some(&String::from("c")).cloned());     // → Some("c")

// bool → Option
println!("{:?} {:?}", (3 > 2).then(|| "yes"), (1 > 2).then_some("no")); // → Some("yes") None

// combine two Options
println!("{:?}", Some(1).zip(Some("a")));  // → Some((1, "a"))

// pattern-match or bail
use std::collections::HashMap;
let cfg: HashMap<&str, &str> = HashMap::from([("port", "8080")]);
let Some(p) = cfg.get("port") else { panic!("no port") };
println!("{p}"); // → 8080
```

| Want | Method |
|---|---|
| Option → Result | `ok_or(e)`, `ok_or_else(|| e)` |
| Result → Option | `ok()`, `err()` |
| transform | `map`, `map_err`, `and_then` |
| default | `unwrap_or`, `unwrap_or_else`, `unwrap_or_default` |
| early return | `?` (Result: converts the error with `From`; Option: returns `None`) |
| borrow inside | `as_ref`, `as_deref`, `as_mut` |
| conditions | `filter`, `is_some_and`, `is_ok_and` |
| layers | `transpose`, `flatten`, `zip` |
| `Option<&T>` → `Option<T>` | `copied` (Copy types), `cloned` |
| bool → Option | `then(|| v)` (lazy), `then_some(v)` |
| bail | `let Some(x) = … else { return … };` |

**`_or` vs `_or_else`:** the `_else` versions take a closure and only run it when needed — use them when the default is expensive (allocates, calls a function).

---

## 5. Collections

```rust
let v = vec![1, 2, 3];
let sl: &[i32] = &v;          // Vec → slice (deref)
let sl2 = v.as_slice();       // explicit
let back: Vec<i32> = sl.to_vec(); // slice → Vec (copies)

let arr = [1, 2, 3];
println!("{:?} {:?}", Vec::from(arr), arr.to_vec()); // → [1, 2, 3] [1, 2, 3]

let a8: [u8; 3] = vec![1u8, 2, 3].try_into().unwrap(); // Vec → array (length must match)
let bad: Result<[u8; 3], _> = vec![1u8, 2].try_into();
println!("{}", bad.is_err()); // → true

use std::collections::{BTreeMap, HashMap, HashSet};
let hm: HashMap<&str, usize> = ["a", "bb"].iter().map(|s| (*s, s.len())).collect();
println!("{}", hm["bb"]);  // → 2
let hs: HashSet<i32> = vec![1, 1, 2].into_iter().collect();
println!("{}", hs.len());  // → 2
let bt: BTreeMap<&str, i32> = [("b", 2), ("a", 1)].into_iter().collect();
println!("{bt:?}");        // → {"a": 1, "b": 2}   (BTreeMap is sorted)

let mut pairs: Vec<(&str, i32)> = HashMap::from([("b", 2), ("a", 1)]).into_iter().collect();
pairs.sort();
println!("{pairs:?}");     // → [("a", 1), ("b", 2)]   (HashMap order is random — sort if it matters)

// all-or-nothing collects
let all: Result<Vec<i32>, _> = ["1", "2"].iter().map(|s| s.parse::<i32>()).collect();
println!("{all:?}");       // → Ok([1, 2])   (stops at the first Err)
let opts: Option<Vec<i32>> = vec![Some(1), None].into_iter().collect();
println!("{opts:?}");      // → None
```
**`collect()` is the universal converter** — the *target type* decides what gets built (Vec, HashMap, HashSet, String, BTreeMap, `Result<Vec<_>,_>`, …). Python needs `list()`, `dict()`, `set()`, `"".join()` — Rust has one method and a type annotation.

---

## 6. Smart pointers, `Cow`, paths, durations

```rust
use std::borrow::Cow;
use std::sync::Arc;

let a = Arc::new(vec![1, 2]);
let a2 = Arc::clone(&a);       // copies the pointer, not the Vec
println!("{} {}", Arc::strong_count(&a), a2.len()); // → 2 2

let cow: Cow<str> = Cow::Borrowed("x");
let owned: String = cow.into_owned();   // Cow → String (copies only if it was borrowed)

let path = std::path::PathBuf::from("/tmp/a.txt");
println!("{} {:?}", path.to_string_lossy(), path.file_name()); // → /tmp/a.txt Some("a.txt")

let d = std::time::Duration::from_millis(1500);
println!("{} {}", d.as_secs(), d.as_millis()); // → 1 1500   (as_millis returns u128)
```
| Type | Use |
|---|---|
| `Box<T>` | one owner, value on the heap |
| `Rc<T>` | shared ownership, single thread |
| `Arc<T>` | shared ownership across threads/tasks (axum state) |
| `Cow<'_, T>` | "borrowed if possible, owned if needed" — returned by `from_utf8_lossy`, `to_string_lossy` |

---

## 7. Common mistakes

1. **`as` for narrowing** — `300 as u8` is 44, silently. Use `try_from` unless wrapping is what you want.
2. **`.into()` without a known target type** — "type annotations needed". Annotate the variable or use `Target::from(x)`.
3. **`parse` without trimming** — `" 42".parse::<i32>()` fails.
4. **`len()` as character count** — it's bytes; use `chars().count()` for characters.
5. **`unwrap_or(expensive())`** — `expensive()` runs even when the value exists; use `unwrap_or_else(|| expensive())`.
6. **`&String` / `&Vec<T>` parameters** — take `&str` / `&[T]` instead.
7. **Implementing `Into`** — implement `From`; `Into` follows.
