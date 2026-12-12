# 03 — Channels

Channels are the primary communication mechanism in both languages, but their design, syntax, and semantics differ significantly.

## Go: Built-in Channel Expressions

### Declaration

```go
ch := make(chan int)          // unbuffered
ch := make(chan int, 3)       // buffered with capacity 3
```

### Core Operations

| Operation | Syntax | Behavior |
|-----------|--------|----------|
| Send | `ch <- 42` | Blocks if no receiver (unbuffered) or buffer full (buffered) |
| Receive | `x := <-ch` | Blocks if no sender (unbuffered) or sender closed |
| Close | `close(ch)` | Closes the channel; receivers get `ok, open := <-ch` where `open` is `false` after close |
| Range | `for v := range ch { ... }` | Iterates until channel is closed; `ok` becomes `false` |
| Select | `select { case ch <- 1: ... case <-ch: ... default: ... }` | Non-blocking with default; picks randomly if multiple ready |

### Key Properties

| Property | Behavior |
|----------|----------|
| **Default: unbuffered** | Send blocks until receiver ready; receive blocks until sender sent — rendezvous synchronization |
| **Buffered** | `make(chan T, N)`; allows up to N sends without corresponding receives |
| **Close** | Only the sender should close; receivers can test `ok` after close; panic if you close an already-closed channel |
| **Garbage Collection** | Channel resources freed when both sender and receiver are out of scope |
| **Select Default** | `default:` case runs if no case is ready; prevents blocking forever |

### Common Patterns

```go
// Producer-Consumer with buffered channel
func producer(ch chan<- int, count int) {
    for i := 0; i < count; i++ {
        ch <- i // blocks if buffer full
    }
    close(ch) // signal done
}

func consumer(ch <-chan int) {
    for v := range ch {
        println(v) // ranges until close
    }
}

func main() {
    ch := make(chan int, 10) // buffer 10 items
    go producer(ch, 100)
    consumer(ch)
}
```

```go
// select with default (never block)
func checkSelect(ch <-chan int) {
    select {
    case v, ok := <-ch:
        if ok {
            println("received:", v)
        } else {
            println("channel closed")
        }
    default:
        println("no data available yet")
    }
}
```

## Rust: `std::sync::mpsc` and `crossbeam-channel`

Rust does not have built-in channel syntax; channels are provided by the standard library (`mpsc`) or third-party crates (`crossbeam`, `tokio` for async).

### `std::sync::mpsc` (Multi-Producer, Single-Consumer)

```rust
use std::sync::mpsc;
use std::thread;

let (tx, rx) = mpsc::channel();

// Send from multiple threads
for i in 0..3 {
    let tx = tx.clone(); // clone the transmitter
    thread::spawn(move || {
        tx.send(i * 10).unwrap();
    });
}

// Receive in main thread
for v in rx {
    println!("got: {v}");
}
// rx iterates until all senders are dropped (closed implicitly)
```

**Properties:**

| Property | Behavior |
|----------|----------|
| **Direction** | `tx: ThreadSender<T>`, `rx: Receiver<T>` |
| **Buffering** | `mpsc::channel()` is **unbuffered** by default |
| **Buffered** | `mpsc::channel(N)` creates a bounded channel |
| **Close** | Implicit: drop the original `tx`; `rx` iteration ends when all senders dropped |
| **Error on send** | `tx.send(v)` returns `Result<T, SendError>` (full channel) |
| **Iteration** | `for v in rx` — ends when all producers dropped; no `close()` call needed |

### `crossbeam-channel` (More Features)

```rust
use crossbeam::channel;

let (tx, rx) = crossbeam::channel::bounded(10); // buffered from start

// Multiple producers, multiple consumers
for i in 0..5 {
    let tx = tx.clone();
    thread::spawn(move || {
        tx.send(i).unwrap();
    });
}

for v in rx {
    println!("got: {v}");
}
// Can also use select! with crossbeam
```

### Comparison: Go Channels vs Rust Channels

| Aspect | Go | Rust (mpsc) |
|----------|-----|-----------|
| **Syntax** | `ch <- 1` / `<-ch` / `close(ch)` / `for v := range ch` | `tx.send(v)` / `rx.recv()` / implicit drop / `for v in rx` |
| **Buffering** | `make(chan T, N)` explicit | `mpsc::channel(N)` explicit; `()` is unbuffered |
| **Close semantics** | Sender must `close(ch)`; receiver tests `ok` after close | Sender dropped → receiver iteration ends; no explicit close |
| **Error on full** | `ch <- v` blocks (buffered) or panics (unbuffered + full) | `tx.send(v)` returns `Err(SendError)` |
| **Select** | `select { case ... default ... }` built-in | `crossbeam::select!` or manual `try_recv` in loop |
| **Multiple consumers** | Not built-in; use `pipeline` pattern (fan-out) | `mpsc` is single-consumer; use `broadcast` channel or `crossbeam` for multi-consumer |

### Comparison Table

| Feature | Go Channel | Rust mpsc | Rust crossbeam | Rust tokio (async) |
|---------|-----------|-----------|----------------|---------------------|
| **Built-in** | ✅ | ✅ (std) | ❌ (crate) | ❌ (crate) |
| **Buffered** | `make(chan T, N)` | `mpsc::channel(N)` | `bounded(N)` | `channel_capacity(N)` |
| **Close** | `close(ch)` explicit | implicit on drop | explicit or implicit | `exit` handling |
| **Select** | `select { ... }` built-in | manual loop + `try_recv` | `select!` macro | `tokio::select!` macro |
| **Multi-consumer** | Pipeline pattern | One consumer only | `split` + multiple `rx` | `pub/sub` pattern |
| **Backpressure** | Automatic (buffer full = block) | Automatic (full = `Err`) | Automatic | Manual (watermarks) |
| **Context cancellation** | `select` with `time.After` | `tokio::time::timeout` | `crossbeam` events | `tokio::select!` + `cancel` |

## Exercise: Channel Buffering

**Goal**: Build a producer-consumer benchmark in both languages to compare buffered vs unbuffered channels.

### Go Implementation

```go
package main

import (
    "fmt"
    "time"
)

func producer(ch chan<- int, count int, wg *sync.WaitGroup) {
    defer wg.Done()
    for i := 0; i < count; i++ {
        ch <- i // blocks if buffer full (unbuffered) or waits (buffered)
    }
    close(ch) // signal done
}

func main() {
    const goroutines = 10
    const items = 1000
    
    // Test 1: unbuffered
    ch1 := make(chan int)
    var wg sync.WaitGroup
    for g := 0; g < goroutines; g++ {
        wg.Add(1)
        go producer(ch1, items, &wg)
    }
    // Receive in main
    go func() {
        for v := range ch1 {
            _ = v
        }
        wg.Done()
    }()
    wg.Wait()
    println("unbuffered done")
    
    // Test 2: buffered capacity 10
    ch2 := make(chan int, 10)
    wg = sync.WaitGroup{}
    for g := 0; g < goroutines; g++ {
        wg.Add(1)
        go producer(ch2, items, &wg)
    }
    go func() {
        for v := range ch2 {
            _ = v
        }
        wg.Done()
    }()
    wg.Wait()
    println("buffered(10) done")
}
```

### Rust Implementation

```rust
use std::sync::mpsc;
use std::thread;
use std::time::Instant;

fn producer(tx: mpsc::Sender<int>, count: int) {
    for i in 0..count {
        tx.send(i).expect("sender closed");
    }
    drop(tx); // implicitly close
}

fn main() {
    const GOROUTINES: usize = 10;
    const ITEMS: usize = 1000;
    
    // Test 1: unbuffered
    let (tx1, rx1) = mpsc::channel();
    let start = Instant::now();
    for _ in 0..GOROUTINES {
        let tx = tx1.clone();
        thread::spawn(move || {
            producer(tx, ITEMS);
        });
    }
    for v in rx1 {
        // consume
    }
    let dur1 = start.elapsed();
    println!("unbuffered: {:?}", dur1);
    
    // Test 2: buffered capacity 10
    let (tx2, rx2) = mpsc::channel::<int>(10);
    let start = Instant::now();
    for _ in 0..GOROUTINES {
        let tx = tx2.clone();
        thread::spawn(move || {
            producer(tx, ITEMS);
        });
    }
    for v in rx2 {
        // consume
    }
    let dur2 = start.elapsed();
    println!("buffered(10): {:?}", dur2);
}
```

### Expected Learnings

- How does Go's `select default` compare to Rust's manual `try_recv` loop?
- What are the throughput numbers for unbuffered vs buffered in each language?
- How does the "close vs drop" semantics affect program structure?
- Does buffering change the blocking behavior fundamentally, or just the timing?

## Further Reading

- Go: ["Go Channels"](https://go.dev/tour/concurrency/2) (tour)
- Go: ["Effective Go - Concurrency"](https://go.dev/effectivego/#concurrency)
- Rust: ["std::sync::mpsc"](https://doc.rust-lang.org/std/sync/mpsc/) docs
- Rust: ["crossbeam-channel"](https://docs.rs/crossbeam-channel/latest/crossbeam_channel/) docs
- Both: ["Comparing Go Channels and Rust Channels"](https://dev.to/comparing-go-and-rust-channels-5g3) (community articles)