# Go vs Rust Advanced Internals Comparison

A side-by-side comparison for intermediate Go and Rust developers who want to
understand what actually happens under the hood: threading, memory management,
channels, synchronization, panic propagation, and benchmarking.

Every concept has a chapter in `docs/` and a runnable Go + Rust implementation
in `07-exercises/`.

## Topics

| # | Chapter | Go | Rust |
|---|---|---|---|
| 1 | [Threading models](docs/01-threading-models.md) | GMP scheduler, goroutines | `std::thread`, async/await, `Send`/`Sync` |
| 2 | [Memory models](docs/02-memory-models.md) | tricolor GC, escape analysis | ownership, `Arc`, no GC |
| 3 | [Channels](docs/03-channels.md) | built-in `chan`, `select` | `mpsc`, `crossbeam-channel`, tokio |
| 4 | [Synchronization](docs/04-synchronization.md) | `Mutex`, `RWMutex`, `atomic` | `Mutex`, `RwLock`, poisoning, atomics |
| 5 | [Panic handling](docs/05-panic-handling.md) | `defer` + `recover` | `catch_unwind`, `join()` |
| 6 | [Benchmarking](docs/06-benchmarking.md) | `go test -bench`, pprof | `criterion.rs`, `black_box` |
| 7 | [Exercises](07-exercises/) | 7 runnable programs | 7 matching programs |

## Quick start (Windows + WSL)

Both toolchains run in WSL:

```bash
go version        # 1.22+ tested
rustc --version   # 1.100+ tested
```

Run a Go exercise from the repo root:

```bash
go run ./07-exercises/exercise01-channel-buffers/go
```

Run a Rust exercise:

```bash
rustc --edition 2021 -O \
  07-exercises/exercise01-channel-buffers/rust/main.rs -o /tmp/ex01
/tmp/ex01
```

Or run everything at once:

```bash
bash scripts/run-all.sh
bash scripts/benchmark.sh
```

## Repository layout

```
golang-rust-compare/
├── README.md
├── docs/
│   ├── 01-threading-models.md
│   ├── 02-memory-models.md
│   ├── 03-channels.md
│   ├── 04-synchronization.md
│   ├── 05-panic-handling.md
│   └── 06-benchmarking.md
├── 07-exercises/
│   ├── exercise01-channel-buffers/      # unbuffered vs buffered
│   ├── exercise02-deadlock-patterns/    # ordering, try_lock, watchdog
│   ├── exercise03-performance-comparison/
│   ├── exercise04-error-propagation/    # recover vs catch_unwind
│   ├── exercise05-lightweight/          # goroutines vs futures
│   ├── exercise06-rwlock-patterns/      # readers vs writer
│   └── exercise07-fire-and-forget/      # detached work, shutdown
├── scripts/
│   ├── run-all.sh
│   └── benchmark.sh
├── go.mod
└── LICENSE
```

Each exercise directory contains a `README.md`, `go/main.go`, and
`rust/main.rs`.

## Conventions

- Every Rust file is a standalone binary: `rustc --edition 2021 -O`.
- Every Go file is part of one module (`go.mod`) and is run with `go run`.
- `go test -bench` and `criterion.rs` examples live in the chapters, not in the
  exercises, to keep the exercise builds dependency-free.
- Numbers are from WSL2 on a 12-core machine. Treat them as shapes, not
  absolute truths.

## License

MIT — see [LICENSE](LICENSE).
