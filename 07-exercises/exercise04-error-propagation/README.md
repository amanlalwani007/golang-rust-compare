# Exercise 04 — Error propagation

How each language surfaces a failure that happens on another thread.

| Mode | Go | Rust |
|---|---|---|
| `safe` | `recover()` in each goroutine, error sent on a channel | `catch_unwind`, panic sent back as data |
| `panic` | unrecovered panic kills the process | `join()` returns `Err(payload)`, process survives |
| `buffer` | pool keeps the first error in a size-1 channel | pool keeps the first payload in a `Mutex<Option<_>>` |

```bash
go run ./07-exercises/exercise04-error-propagation/go safe
go run ./07-exercises/exercise04-error-propagation/go buffer
go run ./07-exercises/exercise04-error-propagation/go panic   # exits 2
```

```bash
rustc --edition 2021 -O 07-exercises/exercise04-error-propagation/rust/main.rs -o /tmp/ex04
/tmp/ex04 safe
/tmp/ex04 buffer
/tmp/ex04 panic
```

## What to look for

- `recover()` only works on the goroutine that is panicking. A parent cannot
  recover a child's panic — each worker must own its recovery.
- An unrecovered Go panic terminates the whole process, even from a goroutine.
- An unrecovered Rust panic in a child thread unwinds that thread only; `join()`
  reports it. With `panic = "abort"` in `Cargo.toml` it aborts the process too.
- `catch_unwind` needs `UnwindSafe`; `AssertUnwindSafe` is a promise that
  observing a possibly-broken value is acceptable.
- `panic::set_hook` / `debug.Stack` are how you log the failure with context.
