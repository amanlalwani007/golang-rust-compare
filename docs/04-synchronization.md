# 04 — Synchronization Primitives

Comparing Go's `sync` package with Rust's `std::sync` for mutual exclusion, read-write locks, and atomic operations.

## Go: `sync` Package

### `sync.Mutex` & `sync.RWMutex`

```go
var mu sync.Mutex          // exclusive mutex
var rw sync.RWMutex       // read-write mutex

// Exclusive lock
mu.Lock()
defer mu.Unlock()
// critical section

// Read lock (multiple can hold simultaneously)
rw.RLock()
defer rw.RUnlock()
// critical section (read-only)

// Write lock (exclusive; wait for readers to finish)
rw.Lock()
defer rw.Unlock()
// critical section (write)
```

**Properties:**

| Property | Behavior |
|----------|----------|
| **Fairness** | Go 1.9+: `sync.Mutex` is fair by default (FIFO); `sync.RWMutex` is not fair |
| **Lock poisoning** | If a goroutine panics while holding the mutex, the mutex becomes "poisoned". `Lock()` returns `Err`; use `Unlock()` then `Reset()` to recover. |
| **Performance** | `Mutex`: optimized for short critical sections; `RWMutex`: optimized for read-heavy workloads |
| **Deadlock** | Programmer responsibility; same patterns as Rust (opposite lock ordering = deadlock) |

### `sync.Once`

```go
var init sync.Once

func initConfig() {
    init.Do(func() {
        // runs exactly once, even with concurrent callers
        fmt.Println("config initialized")
    })
}
```

### `sync.Cond`

```go
var cond sync.Cond
var queue = make(chan int)

func producer() {
    cond.Lock()
    queue <- 42
    cond.Signal()   // wake one waiter
    cond.Broadcast() // wake all waiters
    cond.Unlock()
}

func consumer() {
    cond.Lock()
    for len(queue) == 0 {
        cond.Wait() // releases mutex and sleeps until signaled
    }
    val := <-queue
    cond.Unlock()
    println("consumed:", val)
}
```

## Rust: `std::sync` Package

### `std::sync::Mutex` & `std::sync::RwLock`

```rust
use std::sync::{Mutex, RwLock};

let mu = Mutex::new(5);                // exclusive mutex
let rw = RwLock::new(5);               // read-write lock

// Exclusive lock (guard is RAII-style, auto-released on drop)
{
    let g = mu.lock().unwrap();
    *g = 6;  // mutating through the guard
}

// Read lock (multiple readers can hold simultaneously)
{
    let g = rw.read().unwrap();  // multiple can hold at once
    println!("{}", *g);
}

// Write lock (exclusive; wait for readers to finish)
{
    let g = rw.write().unwrap();
    *g = 6;
}
```

**Properties:**

| Property | Behavior |
|----------|----------|
| **RAII guards** | `MutexGuard` / `RwLockReadGuard` / `RwLockWriteGuard` auto-released on drop (no manual unlock needed) |
| **Poisoning** | If a thread panics while holding the lock, the mutex becomes "poisoned". `lock().unwrap()` panics; use `lock().or_else(|e| e.into_inner())` to recover. |
| **Fairness** | No guaranteed FIFO ordering; OS scheduler determines order. `parking_lot` crate offers fair variants. |
| **Performance** | `Mutex`: fast path for uncontended cases; `RwLock`: allows concurrent reads. |

### `std::sync::Once`

```rust
use std::sync::Once;

static INIT: Once = Once::new();

fn init_config() {
    INIT.call_once(|| {
        println!("config initialized");
    });
}
```

### `std::sync::Condvar`

```rust
use std::sync::{Mutex, Condvar};

let mutex = Mutex::new(Vec::new());
let condvar = Condvar::new();

loop {
    // wait until data is available
    let mut data = mutex.lock().unwrap();
    data = condvar.wait(mutex).0; // releases mutex, sleeps until notified, re-acquires
    
    // process data
    println!("got data: {:?}", data);
}
```

## Comparison: Go `sync` vs Rust `std::sync`

| Aspect | Go | Rust |
|--------|-----|------|
| **API style** | Method calls on mutex value (`mu.Lock()`) | RAII guards (`mu.lock()` returning `MutexGuard`) |
| **Poisoning** | `mutex.IsLocked()` + `mutex.Reset()` after panic; explicit | Automatic via `Mutex::poisoned()`; `unwrap()` panics or `or_else` recovery |
| **RAII** | Manual `Lock()`/`Unlock()` (forgetting `Unlock()` = leak) | Automatic via guard objects; can't forget to unlock |
| **Fairness** | Go 1.9+: Mutex is fair (FIFO) by default; RWMutex is not | No guaranteed fairness; `parking_lot` crate provides fair locks |
| **`sync.Once`** | `sync.Once.Do(f)` | `Once::call_once(|| f)` — same semantics |
| **`sync.Condvar`** | `cond.Wait()`/`Signal()`/`Broadcast()` | `condvar.wait()` / `notify_one()` / `notify_all()` |
| **Type system** | `sync.Mutex` value methods; no separate guard type (though `sync.Once` exists) | `Mutex::lock()` returns `MutexGuard`; `RwLock::read()` returns `RwLockReadGuard` |
| **Performance** | Competitive; Go runtime helps with fairness | Competitive; `parking_lot` crate often faster for contended cases |

### `std::sync::atomic` ( lock-free )

```rust
use std::sync::atomic::{AtomicUsize, Ordering};

let counter = AtomicUsize::new(0);

// Atomic increment (no lock needed)
counter.fetch_add(1, Ordering::SeqCst);

/// Atomic compare-and-swap
counter.compare_exchange_weak(0, 1, Ordering::SeqCst, Ordering::SeqCst);

// Load/store
let v = counter.load(Ordering::Relaxed);
counter.store(1, Ordering::Release);
```

**Properties:**

| Property | Behavior |
|----------|----------|
| **Lock-free** | No OS-level lock; uses CPU `cmpxchg` instruction |
| **Ordering** | `Relaxed`, `Acquire`, `Release`, `SeqCst` (strongest) |
| **Use cases** | Counters, flags, simple state; NOT for complex invariants |
| **Comparison** | Go: `sync/atomic` package (same `AtomicU64`, etc.) | Rust: `std::sync::atomic` (same semantics, ergonomics differ) |

## When to Use Which

| Use Go `sync` when | Use Rust `std::sync` when |
|---------------------|---------------------------|
| You want fair mutexes (Go 1.9+ default) | You want RAII guards (forgetting to unlock is a common Go bug) |
| You prefer method-call API | You want automatic guard cleanup on scope exit |
| You are already in a Go project | You need `RwLock` with read-sharing or `atomic` types frequently |
| You want built-in `Condvar` + `Once` | You need lock-free atomics frequently (`std::sync::atomic`) |

## Exercise Preview

**Exercise 04: RW Lock Patterns** — Implement a read-write counter in both languages:

- **Go**: `sync.RWMutex`; multiple readers can hold simultaneously; writer waits for readers
- **Rust**: `RwLock`; same semantics; compare API ergonomics (Go: `RLock`/`WLock` methods vs Rust: `read()`/`write()` guards)

**Expected learnings:**
- How does Go's `RWMutex` fairness compare to Rust's `RwLock`?
- What are the patterns for safe read-write access without deadlock?
- How does poisoning/recovery differ between the two languages?

## Further Reading

- Go: ["Go Concurrency Patterns"](https://go.dev/blog/concurrency-patterns) (official blog)
- Go: ["Effective Go - Concurrency"](https://go.dev/effectivego/#concurrency)
- Rust: ["std::sync"](https://doc.rust-lang.org/std/sync/) docs
- Rust: ["parking_lot" crate](https://github.com/tailhook/parking_lot) (fair locks, performance)
- Both: ["Data Races: Go vs Rust"](https://www.elastic.co/guide/en/observability/current/go-rust-data-races.html) comparison