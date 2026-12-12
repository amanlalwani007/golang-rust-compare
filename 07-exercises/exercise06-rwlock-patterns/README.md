# Exercise 06 — Read-write lock patterns

Three experiments with `sync.RWMutex` vs `sync.Mutex` and `RwLock` vs `Mutex`:

1. eight readers hold the lock for 100 ms each — readers overlap under the
   read-write lock and serialize under the plain mutex;
2. a read-heavy microbenchmark with tiny critical sections;
3. a writer holding the lock while four readers wait.

```bash
go run ./07-exercises/exercise06-rwlock-patterns/go
rustc --edition 2021 -O 07-exercises/exercise06-rwlock-patterns/rust/main.rs -o /tmp/ex06 && /tmp/ex06
```

## What to look for

- Experiment 1 is the ideal case: `RWMutex`/`RwLock` is ~8× faster with 8
  readers, because the reads genuinely run at the same time.
- Experiment 2 is the common case: with nanosecond critical sections the plain
  mutex wins. Reader bookkeeping and cache-line contention cost more than the
  parallelism gains.
- Writers exclude readers and other writers. A waiting writer blocks new
  readers, which prevents writer starvation.
- Go: `RWMutex` is not upgradable — `Lock` while holding `RLock` deadlocks.
  Rust: the same with `write()` while holding `read()`.
- Rust poisons a lock when a thread panics while holding it; Go leaves the
  mutex unlocked and does not track ownership.
