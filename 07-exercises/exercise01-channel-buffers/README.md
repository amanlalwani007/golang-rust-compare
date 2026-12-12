# Exercise 01 — Channel buffering

Compare unbuffered vs buffered channels on throughput and round-trip latency.

| Language | File | Run |
|---|---|---|
| Go | `go/main.go` | `go run ./07-exercises/exercise01-channel-buffers/go` |
| Rust | `rust/main.rs` | `rustc --edition 2021 -O rust/main.rs -o /tmp/ex01 && /tmp/ex01` |

## What to look for

- Unbuffered channels are a rendezvous: every send blocks until a receiver is
  ready. Buffered channels decouple the two sides.
- Go `make(chan T, n)` and Rust `mpsc::sync_channel(n)` are both bounded
  buffers; `mpsc::channel()` is unbuffered.
- Bigger buffers usually raise throughput but delay backpressure and cost
  memory per channel.
- Only one goroutine/owner should close a shared Go channel after all senders
  finish (`WaitGroup` + one closer). Rust closes implicitly when every `Sender`
  is dropped.

## Try it

1. Change `producers` and `items` and watch how the gap between capacity 0 and
   capacity 1000 changes.
2. Set capacity far above the total item count. Does throughput improve?
3. Explain why the Rust bounded(10) run is slower than unbuffered here — the
   OS blocks senders on a full buffer, while the unbuffered run relies on
   `recv()` handing off directly.
