# Exercise 03 — Performance comparison

Four micro-benchmarks, mirrored in both languages:

1. channel throughput (unbuffered, bounded 10, bounded 1000)
2. mutex contention (8 workers × 100k increments)
3. read-write lock (6 readers × 50k, 2 writers × 10k)
4. task creation (Go: 100k goroutines; Rust: 10k OS threads)

```bash
go run ./07-exercises/exercise03-performance-comparison/go
rustc --edition 2021 -O 07-exercises/exercise03-performance-comparison/rust/main.rs -o /tmp/ex03 && /tmp/ex03
```

## Reading the numbers

- Absolute numbers vary with CPU, WSL, and load. Compare shapes, not decimals.
- Rust's `bounded(10)` channel is slow here because `sync_channel` blocks the
  OS thread when the buffer is full; Go parks the goroutine instead.
- Rust cannot spawn 100k OS threads cheaply — that is the point. The Go
  goroutine number and the Rust thread number measure different things; use
  `exercise05` and `exercise07` for the fair async comparison.
- Mutex/RwLock numbers are dominated by cache-line bouncing. Fewer, longer
  critical sections usually beat more, shorter ones.

For statistically sound measurements use `go test -bench` and `criterion.rs`
(see `docs/06-benchmarking.md`).
