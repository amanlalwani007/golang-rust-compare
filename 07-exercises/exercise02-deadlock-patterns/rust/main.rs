use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::thread;
use std::time::Duration;

// Exercise 02 — Deadlock patterns (Rust side).
//
// Usage:
//   rustc -O main.rs -o deadlock
//   ./deadlock safe
//   ./deadlock trylock
//   ./deadlock deadlock
//
// "safe" uses a global lock order (A then B) and always completes.
// "trylock" releases the first lock when the second cannot be acquired.
// "deadlock" deliberately acquires in opposite order: it hangs, so a
// watchdog thread reports it instead of waiting forever.

type Lock = Arc<Mutex<()>>;

fn safe_acquire(a: Lock, b: Lock) {
    let _ga = a.lock().unwrap();
    thread::sleep(Duration::from_millis(10));
    let _gb = b.lock().unwrap();
    // Guards released in reverse order: _gb then _ga.
}

fn try_acquire(first: Lock, second: Lock, id: usize) {
    for attempt in 0..10 {
        let guard_first: MutexGuard<'_, ()> = match first.try_lock() {
            Ok(g) => g,
            Err(TryLockError::WouldBlock) => {
                thread::sleep(Duration::from_millis(2 * (attempt + 1) as u64));
                continue;
            }
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
        };

        match second.try_lock() {
            Ok(_guard_second) => {
                println!(
                    "thread {id}: acquired both locks on attempt {}",
                    attempt + 1
                );
                return;
            }
            Err(TryLockError::WouldBlock) => {
                // Release the first lock so the other thread can progress.
                drop(guard_first);
                thread::sleep(Duration::from_millis(2 * (attempt + 1) as u64));
            }
            Err(TryLockError::Poisoned(e)) => {
                drop(guard_first);
                drop(e.into_inner());
                return;
            }
        }
    }
    println!("thread {id}: gave up after 10 attempts");
}

fn deadlock_demo() {
    let a = Arc::new(Mutex::new(()));
    let b = Arc::new(Mutex::new(()));

    let (a1, b1) = (Arc::clone(&a), Arc::clone(&b));
    let t1 = thread::spawn(move || {
        let _ga = a1.lock().unwrap();
        thread::sleep(Duration::from_millis(50));
        let _gb = b1.lock().unwrap(); // waits forever
    });

    let (a2, b2) = (Arc::clone(&a), Arc::clone(&b));
    let t2 = thread::spawn(move || {
        let _gb = b2.lock().unwrap();
        thread::sleep(Duration::from_millis(50));
        let _ga = a2.lock().unwrap(); // waits forever
    });

    // Watchdog: the two worker threads are stuck. Note that unlike Go, a
    // deadlocked OS thread does not stop other threads; the main thread can
    // still observe and report it.
    thread::sleep(Duration::from_millis(500));
    println!("DEADLOCK: both mutexes are still held after 500ms");
    println!("main thread is still alive and can report it; exiting the process");

    // Exiting kills the stuck threads. A production service would instead
    // abort the task, dump backtraces, or restart the worker pool.
    drop((t1, t2));
    std::process::exit(1);
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "safe".to_string());

    let a = Arc::new(Mutex::new(()));
    let b = Arc::new(Mutex::new(()));

    match mode.as_str() {
        "safe" => {
            println!("lock ordering: every thread takes A then B");
            let (a1, b1) = (Arc::clone(&a), Arc::clone(&b));
            let (a2, b2) = (Arc::clone(&a), Arc::clone(&b));
            let t1 = thread::spawn(move || safe_acquire(a1, b1));
            let t2 = thread::spawn(move || safe_acquire(a2, b2));
            t1.join().unwrap();
            t2.join().unwrap();
            println!("completed without deadlock");
        }
        "trylock" => {
            println!("try_lock: never block on the second lock");
            let (a1, b1) = (Arc::clone(&a), Arc::clone(&b));
            let (a2, b2) = (Arc::clone(&a), Arc::clone(&b));
            // Opposite order on purpose; try_lock + backoff prevents the
            // deadlock that blocking lock() would produce.
            let t1 = thread::spawn(move || try_acquire(a1, b1, 1));
            let t2 = thread::spawn(move || try_acquire(b2, a2, 2));
            t1.join().unwrap();
            t2.join().unwrap();
            println!("completed without deadlock");
        }
        "deadlock" => {
            println!("acquiring A then B in one thread, B then A in the other");
            deadlock_demo();
        }
        other => {
            eprintln!("unknown mode {other:?}; use safe, trylock, or deadlock");
            std::process::exit(2);
        }
    }
}
