# 02 — Memory Models

How each language manages memory during concurrent execution is a fundamental differentiator. Go uses a concurrent garbage collector; Rust enforces ownership at compile time.

## Go: Concurrent Mark-and-Sweep GC

### Overview

Go's garbage collector is **concurrent**, **tri-color**, and **incremental**. It runs alongside your program and does not stop the world for every allocation (though stop-the-world pauses still occur for initial marking and at certain safepoints).

### Key Phases (simplified)

1. **Write Barrier** — On every pointer write (`p = q`), the runtime records that `p`'s old generation may reference `q`'s generation. This is what makes the collector "concurrent."
2. **Marking** — Starting from GC roots (stack, globals), traverse all reachable objects, coloring them gray → black. Concurrent mutators run in parallel; the write barrier ensures no references are lost.
3. **Sweeping** — Free unreachable objects. Can be concurrent or stop-the-world depending on generation.

### GC Pause Times

| Phase | Typical Duration | When it Happens |
|-------|-----------------|-----------------|
| Initial Mark | ~1ms for 1GB heap | At function call safepoints |
| Concurrent Mark | Overlaps with program execution | Most of the GC cycle |
| Final Mark | ~1ms for 1GB heap | At function call safepoints |
| Stop-the-World (finalizer, etc.) | ~5-30ms depending on heap size & finalizer count | Rare, configurable |

### `GOMEMLIMIT` & `GOGC`

| Variable | Default | Effect |
|----------|---------|--------|
| `GOGC` | `100` | Heap growth trigger: GC runs when heap grows by 100% since last GC. Set to `200` for fewer pauses, more memory. |
| `GOMEMLIMIT` | `0` (disabled) | Hard memory limit; Go exits with `fatal: out of memory` when exceeded. |

### `runtime/pprof` for GC Analysis

```go
import _ "net/http/pprof"

func main() {
    // Enable at runtime: go tool pprof -http=:8080 http://localhost:6060/debug/heap
    // Or: go pprof -top ./prog
    // Key functions: gc_alloc_fast, gcSpann, markassist, ...
}
```

### Go Concurrency + GC

| Pattern | GC Impact |
|---------|-----------|
| Many goroutines holding references | Increases root set; may increase GC pause time |
| `sync.Pool` | Reuses objects across requests; reduces GC pressure (but not safe for all data) |
| `sync.Mutex` + shared structs | Write barrier active; no extra GC cost beyond normal |
| Goroutine leaks (closed channel, still-holding ref) | Memory stays reachable; avoid by ensuring all channels are drained |

## Rust: Ownership + Borrow Checker

### Overview

Rust has **no garbage collector**. Memory is managed through:

1. **Ownership** — Each value has a single owner. When the owner goes out of scope, `Drop` runs.
2. **Borrowing** — `&T` (shared) and `&mut T` (exclusive) borrows are checked at compile time.
3. **Reference Counting** — `Rc` (single-threaded) and `Arc` (multi-threaded) keep a count; zero → drop.
4. **Arena/Pool Allocation** — Manual control; `bumpalo`, `parking_lot` crates.

### The Borrow Checker Rules (simplified)

| Rule | Meaning |
|------|---------|
| Single writer | At most one `&mut T` at a time for a given value |
| Multiple readers | Any number of `&T` at a time, but no `&mut T` may exist simultaneously |
| Lifetime Elision | Compiler assigns lifetimes; must be valid for the borrow's use |
| `Copy` / `Move` | `Copy` types (scalars) are duplicated; `Move` transfers ownership |

### `Rc` vs `Arc` (Reference Counting)

```rust
use std::rc::Rc;          // single-threaded
use std::sync::Arc;       // atomic, thread-safe

// Rc example
let rc = Rc::new(vec![1, 2, 3]);
let rc2 = Rc::clone(&rc);      // increments refcount (cheap, no atomic)
drop(rc2);                       // decrements; if 0, vec dropped

// Arc example (concurrency)
let arc = Arc::new(Mutex::new(0));
let arc2 = Arc::clone(&arc);   // atomic refcount increment
let arc3 = Arc::clone(&arc);

let mut handles = vec![];
for _ in 0..4 {
    let arc = Arc::clone(&arc);
    handles.push(std::thread::spawn(move || {
        let mut g = arc.lock().unwrap();
        *g += 1;
    }));
}
for h in handles { h.join().unwrap(); }
println!("{}", *arc.lock().unwrap()); // 4
```

### `Mutex` + `RwLock` (No GC, Explicit Locking)

```rust
use std::sync::{Mutex, RwLock};
use std::thread;

let data = Mutex::new(vec![1, 2, 3]);

// Exclusive lock
let mut g = data.lock().unwrap();
g.push(4);
drop(g); // auto-release

// Read-write lock (multiple readers OR one writer)
let rw = RwLock::new(5);
{
    let readers = rw.read().unwrap(); // multiple can hold simultaneously
    println!("{}", *readers);
} // read lock dropped here
{
    let writer = rw.write().unwrap(); // exclusive; wait for readers to finish
    *writer = 6;
} // write lock dropped here
```

## Comparison: Go GC vs Rust Ownership

| Aspect | Go | Rust |
|--------|-----|------|
| **Mechanism** | Concurrent tri-color mark-and-sweep GC | Ownership + borrow checker + `Drop` + `Arc<Mutex<T>>` |
| **Pause Times** | ~1-5ms stop-the-world (configurable via `GOGC`) | None (deallocation is deterministic at scope exit) |
| **Programmer Cognitive Load** | "Will this create a GC pause?" | "Will this compile? (borrow checker)" |
| **Heap Growth** | `GOGC=100` → heap doubles between GCs | Heap grows as `Vec::push`, `Box::new`, etc.; no automatic shrink |
| **Concurrent Mutations** | Write barrier handles it; programmer doesn't need to think about it | Programmer must ensure `Send` + no data races (`Mutex`, `RwLock`, `atomic`) |
| **Memory Overhead** | ~1-2% of live data (bitmap, write barrier state) | `Arc` adds 2 words (refcount); `Mutex` adds guard object; no per-object overhead |
| **Leak Detection** | GC can't collect circular refs without `runtime.KeepAlive` | `Rc/Arc` cycles leak (refcount never reaches 0); use `Weak` to break cycles |
| **Real-time Suitability** | Not suitable (nondeterministic pauses) | Suitable if you avoid `Arc<Mutex>` in hot paths; use `static` data or `no_std` |

## Common Patterns: Interop of Both Approaches

| Goal | Go Approach | Rust Approach |
|------|-------------|---------------|
| Share state between goroutines/threads | `channel` messages, `sync.Mutex`, `sync.RWMutex` | `Arc<Mutex<T>>`, `RwLock`, `std::sync::atomic` |
| Cache for performance | `sync.Pool` (reusable across requests) | `lazy_static!` + `Mutex`, or `once_cell::sync::Lazy` |
| Avoid GC pauses for latency-sensitive code | `runtime/pprof` to profile, `GOGC=off` for benchmarking | Use owned data + `Drop`, or `Arc<Mutex>` with short hold times |
| Share data without ownership transfer | `interface{}`, `reflect` (rare) | `Rc` (single-thread), `Arc` (multi-thread), `Weak` for non-owning refs |

## Key Takeaways

1. **Go**: You don't think about memory management most of the time; the GC "just works" but can cause pause times that matter for latency-sensitive services. Use `GOGC` and `GOMEMLIMIT` to tune.

2. **Rust**: You think about memory at every step, but the borrow checker catches data races at compile time. No GC means no pause times, but you must ensure threads don't leak data via `Arc` cycles or forgetting to lock mutexes.

3. **Practical**: Most Go services run fine with default GC. Most Rust services use `Arc<Mutex<T>>` for shared mutable state in a few places, and `Send`-safe data structures everywhere else.

## Further Reading

- Go: ["Golang GC Tuning"](https://go.dev/doc/gcperformance) (official tuning guide)
- Go: ["How Does Go's Garbage Collector Work?"](https://blog.golang.org/program-gc-workings) (deep dive)
- Rust: ["Programming Rust" Chapters on Ownership](https://doc.rust-lang.org/book/ch04-00-understanding-ownership.html)
- Rust: ["Sync and Send"](https://doc.rust-lang.org/book/ch1603.html) chapter
- Both: ["Data Races: Go vs Rust"](https://www.elastic.co/guide/en/observability/current/go-rust-data-races.html) comparison