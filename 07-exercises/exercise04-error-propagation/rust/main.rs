use std::any::Any;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

// Exercise 04 — Error propagation from concurrent work (Rust side).
//
// Three patterns:
//   safe     — catch_unwind inside the thread, send the panic back as data
//   panic    — let a thread panic; join() reports Err(Any) but the process
//              keeps running (unlike Go, an unrecovered Rust panic in a
//              child thread does not abort the process by default)
//   buffer   — a worker pool that keeps the first panic payload
//
// Compile: rustc -O main.rs -o errors
// Run:     ./errors [safe|panic|buffer]
//
// Key internals: catch_unwind requires UnwindSafe. AssertUnwindSafe tells the
// compiler "I accept the risk of observing a broken invariant". A panic in a
// thread is observable through JoinHandle::join() -> Result<T, Box<dyn Any>>.
// A panic when panic = "abort" in Cargo.toml cannot be caught at all.

/// Runs `f`, turning a panic into a printable error message.
fn safe_worker(id: usize) -> Result<usize, String> {
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        if id == 3 {
            panic!("worker {}: invalid input", id);
        }
        id
    }));

    match result {
        Ok(v) => Ok(v),
        Err(payload) => Err(format!("worker {id} panicked: {}", describe(&payload))),
    }
}

/// Extract a readable message from a panic payload.
fn describe(payload: &Box<dyn Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic payload".to_string()
    }
}

/// A thread that panics; join() surfaces the payload as an Err.
fn panic_demo() {
    let handle = thread::spawn(|| {
        panic!("unrecovered panic in thread");
    });

    match handle.join() {
        Ok(()) => println!("thread finished normally"),
        Err(payload) => {
            eprintln!("join() reported a panic: {}", describe(&payload));
            println!("process is still alive — main thread survived");
        }
    }
}

/// Worker pool that records the first panic payload in a mutex-protected slot.
fn pool(jobs: usize) -> Option<String> {
    let first_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let mut handles = Vec::with_capacity(jobs);

    for id in 0..jobs {
        let slot = Arc::clone(&first_error);
        handles.push(thread::spawn(move || {
            let result = panic::catch_unwind(AssertUnwindSafe(|| {
                if id == 5 {
                    panic!("job 5 failed");
                }
            }));
            if let Err(payload) = result {
                let mut guard: MutexGuard<Option<String>> = slot.lock().unwrap();
                if guard.is_none() {
                    *guard = Some(format!("job {id} panicked: {}", describe(&payload)));
                }
            }
        }));
    }

    for h in handles {
        let _ = h.join();
    }

    let guard = first_error.lock().unwrap();
    guard.clone()
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "safe".into());

    match mode.as_str() {
        "safe" => {
            println!("catch_unwind inside each thread, error returned as a value");
            let (tx, rx) = mpsc::channel::<(usize, Result<usize, String>)>();
            let mut handles = Vec::new();
            for id in 0..8 {
                let tx = tx.clone();
                handles.push(thread::spawn(move || {
                    let _ = tx.send((id, safe_worker(id)));
                }));
            }
            drop(tx);
            for h in handles {
                h.join().unwrap();
            }

            let mut failures = 0;
            for (id, res) in rx {
                if let Err(e) = res {
                    failures += 1;
                    println!("worker {id} FAILED: {e}");
                }
            }
            println!("completed; {failures}/8 workers failed");
        }
        "panic" => {
            println!("one thread panics without catch_unwind");
            panic_demo();
        }
        "buffer" => {
            println!("worker pool recording the first panic payload");
            match pool(8) {
                Some(e) => println!("first error: {e}"),
                None => println!("no errors"),
            }
        }
        other => {
            eprintln!("unknown mode {other:?}; use safe, panic, or buffer");
            std::process::exit(2);
        }
    }
}
