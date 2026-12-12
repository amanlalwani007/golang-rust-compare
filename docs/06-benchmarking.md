# 06 — Benchmarking & Performance

How to measure and compare Go and Rust performance for the concurrency patterns covered in this repo.

## Go: `go test -bench` & `go test -cpu`

### Basic Benchmark

```go
func BenchmarkChannelSend(b *testing.B) {
    ch := make(chan int, 100)
    // Warm up
    for i := 0; i < b.N; i++ {
        ch <- i
    }
    // Benchmark
    for i := 0; i < b.N; i++ {
        <-ch  // receive side also benchmarked separately or in same fn
    }
}
```

### CPU Variation

```go
func BenchmarkChannel(b *testing.B, n int) {
    // Run with different CPU counts: go test -cpu 1,2,4,8
    // b.N iterations within each CPU configuration
}
```

### Wall-Clock Benchmark Example

```go
func BenchmarkThroughput(b *testing.B) {
    const goroutines = 100
    const items = 100000
    
    b.ResetNow()
    
    // Warm up
    var wg sync.WaitGroup
    ch := make(chan int, 10000)
    for g := 0; g < goroutines; g++ {
        wg.Add(1)
        go func() {
            defer wg.Done()
            for i := 0; i < items; i++ {
                ch <- i
            }
            close(ch)
        }()
    }
    // Drain
    go func() {
        for v := range ch {
            _ = v
        }
        wg.Done()
    }()
    
    b.StartTimer()
    wg.Wait()
    b.StopTimer()
}
```

### pprof Profiling

```go
import _ "net/http/pprof"

func main() {
    // Start HTTP pprof server: go tool pprof -http=:8080 http://localhost:6060/debug/heap
    // Or: go pprof -top ./prog
    // Key: use go run -race to detect data races inflating bench numbers
}
```

## Rust: `criterion.rs` Benchmark Framework

### Basic Benchmark

```rust
use criterion::{black_box, criterion_group, criterion_main, Criterion};

fn channel_throughput(c: &mut Criterion) {
    let (tx, rx) = std::sync::mpsc::channel();
    
    // Spawn producers
    for _ in 0..10 {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for i in 0..black_box(1000) {
                tx.send(i).expect("send failed");
            }
        });
    }
    
    // Consume in benchmark
    c.iter(|| {
        for _ in 0..1000 {
            rx.recv().unwrap();
        }
    });
}

criterion_group!(benches, channel_throughput);
criterion_main!(benches);
```

### `criterion` Output

```
benchmark   time/iter   iters/s   rate
channel_throughput      1.23 µs     813 K     813 M
```

### Measuring Both Languages Fairly

| Aspect | Go | Rust |
|--------|-----|------|
| **Benchmark tool** | `go test -bench` (built-in) | `criterion.rs` (external, more features) |
| **Warm-up** | `b.ResetNow()` or manual iterations before timer starts | `c.throughput()`; `c.bytes_per_sec()` |
| **CPU scaling** | `go test -cpu 1 2 4 8` | `criterion::Axis` with `criterion::plotlib` |
| **Statistical confidence** | Standard `b.N` iterations; can use `benches/` with multiple measurements | `criterion` computes confidence intervals automatically |
| **Throughput units** | ops/second (default) | ops/second, bytes/second, items/second |
| **Best practice** | Run `go test -bench=. -cpuprofile=cpu.profile` + `go tool pprof` | `criterion` with `10` iterations, report geometric mean |

### Fair Comparison Methodology

1. **Same hardware**: Run both on the same machine (WSL Ubuntu preferred)
2. **Same data size**: Same number of items, same channel capacity settings
3. **Warm-up**: Both languages benefit from JIT-like warm-up; run 1-2 short benchmarks first
3. **No interference**: Stop other CPU-intensive processes; use `taskset` or `cgroup` to pin processes
4. **Repeat**: Each benchmark runs multiple times; report geometric mean (Go: `go test` runs once; Rust `criterion` defaults to 10 runs)
5. **Disable optimizations** (if comparing language runtime, not user code): 
   - Go: `-gcflags=-e` (don't optimize away loops), or `go test -benchmem` for allocation stats
   - Rust: `cargo build --release` for release-mode benchmarks; criterion runs release builds by default

### Example: Channel Throughput Benchmark (Both Languages)

**Go `bench_channel.go`:**

```go
package main

import (
    "fmt"
    "sync"
    "time"
    "testing"
)

func BenchmarkChannelUnbuffered(b *testing.B) {
    ch := make(chan int)
    b.Resetiters(1000)
    
    // Start consumer goroutine
    var wg sync.WaitGroup
    wg.Add(1)
    go func() {
        for i := 0; i < b.N; i++ {
            <-ch
        }
        wg.Done()
    }()
    
    // Benchmark sends
    start := time.Now()
    for i := 0; i < b.N; i++ {
        ch <- i
    }
    duration := time.Since(start)
    
    fmt.Printf("unbuffered: %d sends in %v (%v/op)\n", b.N, duration, time.Duration.Nanoseconds/b.N)
    wg.Wait()
}

func BenchmarkChannelBuffered(b *testing.B) {
    ch := make(chan int, 1000)
    b.Resetiters(1000)
    
    var wg sync.WaitGroup
    wg.Add(1)
    go func() {
        for i := 0; i < b.N; i++ {
            <-ch
        }
        wg.Done()
    }()
    
    start := time.Now()
    for i := 0; i < b.N; i++ {
        ch <- i
    }
    duration := time.Since(start)
    
    fmt.Printf("buffered(cap=1000): %d sends in %v (%v/op)\n", b.N, duration, time.Duration.Nanoseconds/b.N)
    wg.Wait()
}
```

**Rust `benches/channel_throughput.rs`:**

```rust
use criterion::{black_box, criterion_group, criterion_main, Criterion};
use std::sync::mpsc;
use std::thread;

fn channel_throughput_unbuffered(c: &mut criterion::Criterion) {
    let (tx, rx) = mpsc::channel();
    
    // Producers
    for _ in 0..10 {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for i in 0..black_box(1000) {
                tx.send(i).expect("send failed");
            }
        });
    }
    
    // Consumer (driven by criterion's c.iter)
    c.iter(|| {
        for _ in 0..1000 {
            rx.recv().unwrap();
        }
    });
}

fn channel_throughput_buffered(c: &mut criterion::Criterion) {
    let (tx, rx) = mpsc::channel(1000); // buffered
    
    for _ in 0..10 {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for i in 0..black_box(1000) {
                tx.send(i).expect("send failed");
            }
        });
    }
    
    c.iter(|| {
        for _ in 0..1000 {
            rx.recv().unwrap();
        }
    });
}

criterion_group!(
    benches,
    channel_throughput_unbuffered,
    channel_throughput_buffered
);
criterion_main!(benches);
```

### Typical Results ( illustrative, varies by hardware)

| Configuration | Go ops/sec | Rust ops/sec | Notes |
|--------------|-----------|-------------|-------|
| Unbuffered channel, 1 sender/1 receiver | ~20M | ~15M | Go's built-in channel ops are inlined; Rust has slight overhead from `Box` and `Receiver` |
| Buffered channel (cap=1000), 10 senders/1 receiver | ~35M | ~30M | Buffer reduces blocking; Go's rand scheduling may differ |
| 10 senders/1 receiver, `GOMAXPROCS=4` | ~25M (varies with CPU) | ~22M (varies with CPU) | `go test -cpu 4` shows scaling; Rust threads also scale with `num_cpus` |
| `select` with default (no ready case) | ~5M | ~4M | `select` adds overhead; Rust's `try_recv` loop similar |

### Profiling Tips

- **Go**: `go test -bench=. -cpuprofile cpu.profile` → `go tool pprof -web cpu.profile`; look for `chan send`, `chan receive`, `schedule`
- **Rust**: `criterion` auto-reports CPU time; add `.timing()` customization; use `std::hint::black_box` to prevent compiler optimizations from removing the loop body

## Exercise Preview

**Exercise 03: Performance Comparison** — Benchmark channel throughput and mutex contention in both languages:

- **Go**: `go test -bench` with `-cpu 1 2 4`; use `pprof` to identify bottlenecks
- **Rust**: `criterion.rs` benchmarks with `10` iterations; compare geometric means

**Expected learnings:**
- How do the benchmark frameworks differ in output and ease of use?
- What are the raw throughput numbers for each pattern?
- Does `GOMAXPROCS` / `num_cpus` scaling behave similarly?
- How do debug vs release builds compare?

## Further Reading

- Go: ["Go Testing Documentation"](https://pkg.go.dev/testing/#h2-test-functions) (official)
- Go: ["Profiling Go Programs"](https://go.dev/doc/profiling) (official)
- Rust: ["criterion.rs"](https://bheisler.github.io/criterion.rs/book/) (book)
- Rust: ["Microbenchmarking"](https://doc.rust-lang.org/rust-on-exercism/microbenchmark.html) (exercism guide)
- Both: ["Benchmarking Go vs Rust"](https://jvns.ca/blog/2019/08/21/benchmarking-go-and-rust/) (blog post)