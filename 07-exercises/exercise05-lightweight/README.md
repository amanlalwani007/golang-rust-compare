# Exercise 05 — Lightweight concurrency

How cheap is a task? Go answers with goroutines; Rust answers with futures plus
an executor.

```bash
go run ./07-exercises/exercise05-lightweight/go
rustc --edition 2021 -O 07-exercises/exercise05-lightweight/rust/main.rs -o /tmp/ex05 && /tmp/ex05
```

The Rust file includes a ~30-line single-threaded executor (`block_on`,
`block_on_all`) with no external crates, so you can see that async is just
state machines plus a poll loop.

## What to look for

- Go: each goroutine starts at ~2 KiB of stack and grows; the GMP scheduler
  runs them on `GOMAXPROCS` OS threads.
- Rust: an `async fn` call returns a future with no stack of its own; the
  executor decides where it is polled. 100k tasks cost microseconds.
- `std::thread::spawn` is a 1:1 OS thread: a syscall plus a large virtual stack
  reservation. It does not scale to 100k.
- This mini executor busy-polls. Real runtimes register the waker with
  epoll/kqueue/IOCP and sleep until an event arrives.
