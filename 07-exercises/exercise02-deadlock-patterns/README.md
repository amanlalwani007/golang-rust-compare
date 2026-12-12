# Exercise 02 — Deadlock patterns

Two mutexes, two threads, opposite acquisition order. Three strategies:

| Mode | Go | Rust | Result |
|---|---|---|---|
| `safe` | lock A then B everywhere | same | completes |
| `trylock` | release A and back off when B is busy | `try_lock` + backoff | completes |
| `deadlock` | A→B and B→A | same | hangs; a watchdog reports it |

```bash
go run ./07-exercises/exercise02-deadlock-patterns/go safe
go run ./07-exercises/exercise02-deadlock-patterns/go trylock
go run ./07-exercises/exercise02-deadlock-patterns/go deadlock
```

```bash
rustc --edition 2021 -O 07-exercises/exercise02-deadlock-patterns/rust/main.rs -o /tmp/ex02
/tmp/ex02 safe
/tmp/ex02 trylock
/tmp/ex02 deadlock
```

The `deadlock` mode exits with status 1 after the watchdog fires. If you let it
run without the watchdog, both programs would hang until you kill them.

## What to look for

- A global lock order is the cheapest fix and costs nothing at runtime.
- `try_lock` removes the deadlock but adds retries and possible livelock.
- Go's `sync.Mutex.TryLock` is a `bool`; Rust's returns
  `Result<Guard, TryLockError>` where `TryLockError` is either `WouldBlock` or
  `Poisoned`.
- A deadlocked Go program's only detector is the runtime's all-goroutines
  parked panic (or `SIGQUIT`). Rust gives you no detector — design it out. A
  watchdog thread or `parking_lot`'s deadlock detection are the practical
  options.
