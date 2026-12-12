# 05 — Panic & Error Handling in Concurrency

How each language handles failures in concurrent code: recovery, resource cleanup, and process survival.

## Go: `recover()` in deferred functions

### Panic Recovery

```go
func main() {
    defer func() {
        if r := recover(); r != nil {
            println("recovered from panic:", r)
        }
    }()
    
    panic("something went wrong") // panic propagates to main; recovered above
}
```

### Key Properties

| Property | Behavior |
|----------|----------|
| `recover()` | Only works inside a `defer`; shuts down the panic and returns the recovered value |
| `goroutine` level | If a goroutine panics and is not recovered, it dies silently (other goroutines continue) |
| `main` level | If `main` panics and is not recovered, the process exits with exit code 2 (or 1 on some systems) |
| `select` + `default` | Pattern to avoid blocking on a closed channel after a panic |

### Panic in Goroutines

```go
func worker(ch chan<- int) {
    defer func() {
        if r := recover(); r != nil {
            println("worker recovered:", r)
        }
    }()
    
    // something that panics
    panic("oops in worker")
}

func main() {
    ch := make(chan int)
    go worker(ch)
    
    // main continues; the panicked goroutine is gone but main is unaffected
    time.Sleep(time.Second)
    println("main continues after worker panic")
}
```

### Resource Cleanup on Panic

Go does NOT run `defer` for closed channels or released locks when a goroutine panics mid-execution. This is the programmer's responsibility:

```go
// SUBOPTIMAL: if panic occurs, channel may not be closed
func bad() {
    ch := make(chan int)
    go func() {
        defer ch.Close()  // if panic before this line, channel never closed
        panic("oops")
    }()
}

// BETTER: use recover + explicit cleanup
func good() {
    ch := make(chan int)
    go func() {
        defer func() {
            if r := recover(); r != nil {
                close(ch) // ensure cleanup even on panic
            }
        }()
        panic("oops")
    }()
}
```

## Rust: `std::panic::catch_unwind` + `JoinHandle`

### Panic Recovery

```rust
use std::panic::catch_unwind;

fn main() {
    let result = catch_unwind(|| {
        panic!("oops in Rust");
    });
    
    match result {
        Ok(val) => println!("recovered: {:?}", val),
        Err(err) => println!("caught panic: {:?}", err),
    }
}
```

### Key Properties

| Property | Behavior |
|----------|----------|
| `catch_unwind` | Panics are caught; the value returned is `Result<T, Box<dyn Error>>` |
| `thread` level | If a `thread::spawn`'d thread panics and is not joined with `join()`, the panic is printed to stderr and the thread exits |
| `JoinHandle::join()` | Blocks until the thread terminates; if the thread panicked, `join()` returns `Err(JoinError)` containing a `Box<dyn Any>` — you can `resume_unwind()` to re-panic or inspect the panic message |
| `main` level | If the main thread panics and is not caught with `catch_unwind`, the process exits with exit code 1 (via `panic = "abort"` or default unwind) |

### Panic in Spawned Threads

```rust
use std::thread;

fn main() {
    let handle = thread::spawn(|| {
        panic!("oops in thread");
        42 // never reached
    });
    
    // Option 1: just join (panics printed to stderr, join returns Err)
    let result = handle.join();
    println!("join result: {:?}", result);
    
    // Option 2: catch_unwind inside the spawned function
    let handle2 = thread::spawn(|| {
        catch_unwind(|| {
            panic!("contained panic")
        })
    });
    // handle2.join() will return Ok(Err(_)) or Ok(Ok(_))
}
```

### Resource Cleanup

Rust's `Drop` traits RUN even if a thread panics, as long as the `Drop` impl is on values that go out of scope. However, if a thread panics and leaves `Mutex` guards or channels in an inconsistent state, manual recovery may be needed.

```rust
use std::sync::Mutex;
use std::panic::{catch_unwind, UnwindSafe};

struct Guard {
    data: Mutex<i32>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        // This DOES run even if code above panics,
        // as long as the panic happens after the guard goes out of scope
    }
}

fn main() {
    let g = Guard { data: Mutex::new(0) };
    let handle = thread::spawn(|| {
        // g goes out of scope here → Drop runs
        panic!("test");
    });
    // Drop of `g` in main thread also runs
}
```

## Comparison: Go Panic vs Rust Panic

| Aspect | Go | Rust |
|--------|-----|------|
| **Panic propagation** | Panics propagate up goroutine stack; `recover()` in `defer` catches them | Panics propagate up thread stack; `catch_unwind()` catches them; `join()` returns `Result` |
| **Goroutine/thread death** | Panicked goroutine dies silently; other goroutines continue | Panicked thread exits; `join()` lets parent learn about it |
| **Main function panic** | Process exits with code 2 (or 1); can `recover()` in `main` defer | Process exits with code 1 (unwind) or 0 (abort); `catch_unwind` in `main` can recover |
| **Resource cleanup** | `defer` runs until the panic point; after that, channels/locks may be in unknown state | `Drop` impls RUN for values that go out of scope even during panic unwinding (if `UnwindSafe`) |
| **Error type** | `panic()` takes a string/value; `recover()` returns `interface{}` | `panic!` macro; `catch_unwind` returns `Result<T, Box<dyn Error>>`; `JoinError` wraps `Box<dyn Any>` |
| **`select` default pattern** | Common: `select { case <-ch: ... default: ... }` to avoid blocking on closed channel | Less common; typically use `for v in rx` (iterates until sender dropped) or `try_recv` in loop |

### Common Patterns

#### Go: Recover + Channel Close

```go
func producer(ch chan<- int, wg *sync.WaitGroup) {
    defer wg.Done()
    defer close(ch) // ensure channel closed even if panic
    // ... work that might panic ...
    panic("unreachable") // would be recovered by main's defer
}

func main() {
    defer func() {
        if r := recover(); r != nil {
            println("main recovered:", r)
        }
    }()
    
    var wg sync.WaitGroup
    ch := make(chan int)
    go producer(ch, &wg)
    
    // safely consume or select with default
    select {
    case v := <-ch:
        println("received:", v)
    case <-time.After(time.Second):
        println("channel empty/closed after timeout")
    }
}
```

#### Rust: `catch_unwind` + `Join` + `UnwindSafe`

```rust
use std::panic::{catch_unwind, UnwindSafe};
use std::thread;

fn main() {
    // Spawn with UnwindSafe trait bound (automatic for most types)
    let handle = thread::spawn(|| {
        // values captured must be UnwindSafe
        panic!("oops");
    });
    
    // Recover via join
    if let Err(join_err) = handle.join() {
        // The thread panicked; join_err contains a Box<dyn Any>
        if let Ok(err) = join_err.resume_unwind() {
            println!("re-panicked with: {:?}", err);
        } else {
            println!("thread panicked but resumed normally??");
        }
    } else {
        println!("thread completed normally (unexpected after panic)');
    }
    
    // Alternative: catch_unwind inside the thread
    let handle2 = thread::spawn(|| {
        catch_unwind(|| {
            panic!("contained")
        })
    });
    // handle2.join() returns Ok(Ok(val)) or Ok(Err(err))
}
```

## When to Use Which Recovery Strategy

| Use Go `recover()` when | Use Rust `catch_unwind` when |
|-------------------------|------------------------------|
| You want to prevent a goroutine panic from crashing the whole program | You need to catch panics in a thread and continue |
| You want to ensure resource cleanup (close channels, release locks) in the `defer` | You want to inspect the panic value without re-panicking |
| You are OK with the panicked goroutine dying (other goroutines continue) | You need `JoinHandle::join()` to learn if a thread panicked |
| Your project uses Go's default unwind semantics | You are using `no_std` or `panic = "abort"` (catch_unwind may not be available) |

## Further Reading

- Go: ["Defer, Panic, and Recover"](https://go.dev/blog/defer-panic-and-recover) (official blog)
- Go: ["Error Handling and Go"](https://go.dev/blog/error-handling) (philosophy)
- Rust: ["Rust Panics"](https://doc.rust-lang.org/book/ch09-00-handling-panics.html) (book chapter)
- Rust: ["Unwind Safety"](https://doc.rust-lang.org/reference/unsafe-abis/c-unwind.html) (reference)
- Both: ["Comparing Go Panics and Rust Panics"](https://medium.com/@username/comparing-go-and-rust-panics) (community analysis)