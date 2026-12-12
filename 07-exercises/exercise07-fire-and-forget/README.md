# Exercise 07 — Fire-and-forget

What happens when you launch work and never wait for it?

```bash
go run ./07-exercises/exercise07-fire-and-forget/go
rustc --edition 2021 -O 07-exercises/exercise07-fire-and-forget/rust/main.rs -o /tmp/ex07 && /tmp/ex07
```

Both programs demonstrate:

1. reading a shared counter *before* the launched work has finished;
2. Go: 1000 unbounded goroutines vs the same work behind a 16-slot semaphore;
3. Rust: 1000 async tasks vs 1000 OS threads, with completion time and virtual
   memory footprint;
4. a detached task that is killed when `main` returns.

## What to look for

- `go f()` and `thread::spawn` both start work with no lifetime link to the
  caller. If nothing waits, the result may never be observed.
- Go's runtime exits when `main` returns; detached goroutines are lost. Rust's
  `main` returning ends the process; detached threads are killed too.
- Rust: `JoinHandle` dropped ⇒ detached, not cancelled. Go has no handle at
  all — use `context.Context` for cancellation.
- Unbounded spawning is fine for tiny CPU-bound work and dangerous for I/O:
  a slow dependency becomes unbounded memory. The semaphore/sized pool restores
  backpressure.
- Async tasks are not scheduled automatically — they only run when polled by an
  executor. That is why "fire-and-forget" in Rust needs `tokio::spawn` or a
  pool, and even then you should decide what happens on shutdown.
