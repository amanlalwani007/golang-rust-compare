use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

// Exercise 06 — Read-write lock patterns (Rust side).
//
// Two experiments:
//   1. concurrency: N readers hold the lock for 100 ms each. With RwLock
//      they overlap (~100 ms total); with a plain Mutex they serialize.
//   2. throughput: a read-heavy mix of tiny critical sections, where the
//      RwLock bookkeeping can cost more than it saves.
//
// Compile: rustc --edition 2021 -O main.rs -o rwlock
// Run:     ./rwlock
//
// Internals:
//   - RwLock admits many readers or one writer, never both.
//   - Guards are RAII: dropping them releases the lock, even on early return.
//   - A panic while the lock is held poisons it; later lock() calls return
//     Err(PoisonError), unlike Go where the lock is simply left as-is.
//   - read() -> write() upgrade on one thread deadlocks, same as Go.

fn read_hold(name: &str, shared: &Shared, readers: usize, hold: Duration) -> Duration {
    let mut handles = Vec::with_capacity(readers);
    let start = Instant::now();
    for _ in 0..readers {
        let shared = clone_shared(shared);
        handles.push(thread::spawn(move || match shared {
            Shared::Rw(lock) => {
                let _guard = lock.read().unwrap();
                thread::sleep(hold);
            }
            Shared::Mu(lock) => {
                let _guard = lock.lock().unwrap();
                thread::sleep(hold);
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    let elapsed = start.elapsed();
    println!("{name:<8} {readers} readers x {hold:?} each -> {elapsed:?}");
    elapsed
}

enum Shared {
    Rw(Arc<RwLock<Vec<usize>>>),
    Mu(Arc<Mutex<Vec<usize>>>),
}

fn clone_shared(shared: &Shared) -> Shared {
    match shared {
        Shared::Rw(l) => Shared::Rw(Arc::clone(l)),
        Shared::Mu(l) => Shared::Mu(Arc::clone(l)),
    }
}

fn read_heavy(shared: Shared, readers: usize, writers: usize, reads: usize, writes: usize) -> Duration {
    let mut handles = Vec::with_capacity(readers + writers);

    for _ in 0..readers {
        let shared = clone_shared(&shared);
        handles.push(thread::spawn(move || {
            let mut local = 0usize;
            for i in 0..reads {
                match &shared {
                    Shared::Rw(lock) => {
                        let guard = lock.read().unwrap();
                        local += guard[i % guard.len()];
                    }
                    Shared::Mu(lock) => {
                        let guard = lock.lock().unwrap();
                        local += guard[i % guard.len()];
                    }
                }
            }
            std::hint::black_box(local);
        }));
    }

    for id in 0..writers {
        let shared = clone_shared(&shared);
        handles.push(thread::spawn(move || {
            for i in 0..writes {
                match &shared {
                    Shared::Rw(lock) => {
                        let mut guard = lock.write().unwrap();
                        let len = guard.len();
                        guard[i % len] = id;
                    }
                    Shared::Mu(lock) => {
                        let mut guard = lock.lock().unwrap();
                        let len = guard.len();
                        guard[i % len] = id;
                    }
                }
            }
        }));
    }

    let start = Instant::now();
    for h in handles {
        h.join().unwrap();
    }
    start.elapsed()
}

fn main() {
    println!("=== Exercise 06: read-write lock patterns (Rust) ===");

    println!("\n-- 1. readers overlap with RwLock, serialize with Mutex --");
    let rw = Shared::Rw(Arc::new(RwLock::new(vec![])));
    let mu = Shared::Mu(Arc::new(Mutex::new(vec![])));
    let rw_hold = read_hold("RwLock", &rw, 8, Duration::from_millis(100));
    let mu_hold = read_hold("Mutex", &mu, 8, Duration::from_millis(100));
    println!(
        "ratio: Mutex is {:.1}x slower when readers only read",
        mu_hold.as_secs_f64() / rw_hold.as_secs_f64()
    );

    println!("\n-- 2. read-heavy throughput with tiny critical sections --");
    let rw = || Shared::Rw(Arc::new(RwLock::new(vec![0usize; 64])));
    let mu = || Shared::Mu(Arc::new(Mutex::new(vec![0usize; 64])));
    let rw_time = read_heavy(rw(), 8, 2, 50_000, 5_000);
    let mu_time = read_heavy(mu(), 8, 2, 50_000, 5_000);
    println!("RwLock: {rw_time:?}\nMutex:  {mu_time:?}");
    if rw_time < mu_time {
        println!(
            "RwLock is {:.2}x faster here",
            mu_time.as_secs_f64() / rw_time.as_secs_f64()
        );
    } else {
        println!(
            "Mutex is {:.2}x faster here (critical section too short)",
            rw_time.as_secs_f64() / mu_time.as_secs_f64()
        );
    }

    println!("\n-- 3. writer exclusivity --");
    let lock = Arc::new(RwLock::new(0usize));
    let writer_lock = Arc::clone(&lock);
    let writer = thread::spawn(move || {
        let mut guard = writer_lock.write().unwrap();
        println!("writer: holding the write lock for 100ms");
        thread::sleep(Duration::from_millis(100));
        *guard += 1;
    });

    thread::sleep(Duration::from_millis(10)); // let the writer get there first
    let start = Instant::now();
    let mut readers = Vec::new();
    for id in 0..4 {
        let lock = Arc::clone(&lock);
        readers.push(thread::spawn(move || {
            let _guard = lock.read().unwrap();
            println!("reader {id}: entered after {:?}", start.elapsed());
        }));
    }
    writer.join().unwrap();
    for r in readers {
        r.join().unwrap();
    }

    println!("\nTakeaway: RwLock pays off when readers hold the lock long enough");
    println!("to overlap. For nanosecond critical sections a plain Mutex is");
    println!("usually faster. Never call write() while holding read(): it deadlocks.");
}
