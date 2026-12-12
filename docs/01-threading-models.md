# 01 — Threading Models

Go's goroutines and Rust's threads are the primary concurrent abstraction in each language. Understanding when each maps to OS threads and when it doesn't is key to writing efficient concurrent code.

## Go: The GMP Model

**G**oroutines — M**any** goroutines run on a **bounded pool** of OS threads managed by the Go runtime.

**M**achine — The OS threads that actually execute goroutine code.

**P**rocesser — The number of CPU cores available for goroutine execution (set via `GOMAXPROCS`).

### Key Properties

| Property | Behavior |
|----------|----------|
| `goroutine` start-up | ~2KB stack (grows/shrinks), very cheap |
| `GOMAXPROCS` | Defaults to `numCPU`; limits simultaneous goroutine execution |
| Goroutine blocking | If one goroutine blocks (e.g., `syscall`), another on the same P can run |
| Park/unpark | Runtime uses `semacquire`/`msysunpark` for synchronization |
| Channel ops | Sending/receiving on channels may cause parking (waiting for buffer space or a sender/receiver) |

### Goroutine Lifecycle

```go
func main() {
    go func() { /* ... */ }()
    // Runtime decides: is there a free P? If yes, run here.
    // If no available P, the goroutine waits in the run queue.
}
```

### When Does a Goroutine Become an OS Thread?

| Situation | Behavior |
|-----------|----------|
| `GOMAXPROCS=1` + 1 goroutine | 1:1 mapping (the only goroutine runs on the single thread) |
| `GOMAXPROCS=N` + N+1 goroutines | N run on Ps, 1 waits in run queue (M:N scheduling) |
| Blocking syscall (cgo, network with old driver) | Goroutine may be moved to a dedicated thread; `GOMAXPROCS` still limits parallelism |
| `runtime.LockOSThread()` | Goroutine permanently binds to current OS thread (useful for cgo) |
| `runtime.Gosched()` | Yields to scheduler; useful in tight loops |

### Common Patterns

```go
// Launch many goroutines (100k+ is common)
func launch_many() {
    ch := make(chan int, 100000)
    for i := 0; i < 100000; i++ {
        go func(i int) { ch <- i }(i)
    }
    for i := 0; i < 100000; i++ {
        println(<-ch)
    }
}

// Worker pool pattern
func worker_pool(jobs <-chan int, results chan<- int) {
    for i := 0; i < runtime.GOMAXPROCS(0); i++ {
        go func() {
            for j := range jobs {
                results <- j * j
            }
        }()
    }
}
```

## Rust: std::thread + async/await

Rust has two primary concurrency models: OS threads (direct) and async tasks (through an executor).

### `std::thread` — OS Threads

```rust
use std::thread;

let handle = thread::spawn(|| {
    42
});

let result = handle.join().unwrap(); // blocks until thread finishes
```

**Properties:**

| Property | Behavior |
|----------|----------|
| Stack size | Default 2MB per thread (can override with `Builder`) |
| Scheduler | OS scheduler (kernel-level) |
| Migration | OS can migrate threads between CPUs |
| Number | `std::thread::available_parallelism()` gives hint |
| `Send`/`Sync` | Compiler-enforced: `T: Send` required to cross thread boundaries |
| Cancellation | `JoinHandle::join()` blocks + unwinds; or `Result<T, JoinError>` |

### `async`/`await` — Tasks via Executor

```rust
use tokio::main;

#[tokio::main]
async fn main() {
    let handle = tokio::spawn(async {
        42
    }).await;
    println!("{}", handle.unwrap());
}
```

**Properties:**

| Property | Behavior |
|----------|----------|
| Task start-up | ~a few bytes of state (Waker + Context) |
| Executor | User-space scheduler (Tokio, async-std, smol) |
| `await` point | Yields control back to executor |
| Parallelism | Executor decides how many OS threads to use (typically `num_cpus`) |
| Cancellation | Dropping the future cancels at the next `.await` point |

## Comparison: Go Goroutines vs Rust Threads + Async

| Aspect | Go | Rust |
|--------|-----|------|
| Abstraction cost | ~2KB stack, runtime-scheduled | `thread`: 2MB stack, OS-scheduled; `async`: few bytes, executor-scheduled |
| Scheduler | User-space (Go runtime) | `thread`: OS; `async`: user-space executor |
| Parallelism limit | `GOMAXPROCS` (default: all CPUs) | `thread`: OS; `async`: `num_cpus` by default |
| Migration | Runtime may reassign G to P | `thread`: OS migrates; `async`: executor decides |
| Stack overflow | Rare (stack grows automatically) | `thread`: possible with large recursions; `async`: unlikely |
| `Send` check | Channel ops enforce `Send` at compile time | `thread::spawn` requires `F: Send + 'static`; `async` fn must be `Send` if spawned |
| Cancellation | `select` with default, `recover()` in deferred | `.await` cancellation, `catch_unwind`, `abort` handle (Tokio) |

## When to Use Which

| Use Go (goroutines) when | Use Rust threads when | Use Rust async when |
|--------------------------|----------------------|---------------------|
| Thousands of concurrent connections (network servers) | True parallelism for CPU-bound work | I/O-bound work with many concurrent operations |
| Want `GOMAXPROCS` as a simple parallelism limit | Need OS-level thread features (priority, affinity) | Already using Tokio for other async features |
| Accept GC pauses (most Go services) | Need guaranteed no GC (real-time constraints) | Want zero-cost abstractions without GC |
| Prefer a single runtime (no executor dependency) | Need to call non-reentrant C libraries via cgo | Want composition with `Future` traits and `impl Trait` |

## Exercises

- **Exercise 01**: Channel Buffering — Compare Go's buffered channels vs Rust's `mpsc` with varying buffer sizes
- **Exercise 02**: Deadlock Patterns — Classic two-mutex deadlock in both languages
- **Exercise 03**: Performance Comparison — Benchmark channel throughput with increasing goroutine/thread counts
- **Exercise 04**: Panic Handling — Panic in goroutine/thread; observe recovery semantics
- **Exercise 05**: Fibers/Lightweight — 100k goroutines vs 100k async tasks; measure memory
- **Exercise 06**: RW Lock Patterns — Multiple readers + one writer; measure contention
- **Exercise 07**: Async vs Goroutine Fire-and-Forget — Launch 1000 tasks; measure completion time