use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Barrier, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

// Exercise 03 — Performance comparison (Rust side).
//
// Four micro-benchmarks that mirror the Go side:
//   1. channel throughput (unbuffered / bounded)
//   2. Mutex contention
//   3. RwLock readers vs writers
//   4. thread creation overhead
//
// Compile: rustc -O main.rs -o perf
// Run:     ./perf
//
// These are deliberately simple wall-clock measurements. For statistically
// sound numbers use a proper harness (criterion.rs, see docs/06-benchmarking.md).

const PRODUCERS: usize = 8;
const ITEMS_PER_WORKER: usize = 25_000;

fn channel_throughput_unbuffered() -> (Duration, usize) {
    let (tx, rx) = mpsc::channel::<usize>();
    let start = Instant::now();

    let mut handles = Vec::with_capacity(PRODUCERS);
    for _ in 0..PRODUCERS {
        let tx = tx.clone();
        handles.push(thread::spawn(move || {
            for i in 0..ITEMS_PER_WORKER {
                if tx.send(i).is_err() {
                    break;
                }
            }
        }));
    }
    drop(tx);

    let mut count = 0;
    while rx.recv().is_ok() {
        count += 1;
    }
    let elapsed = start.elapsed();

    for h in handles {
        h.join().unwrap();
    }
    (elapsed, count)
}

fn channel_throughput_bounded(capacity: usize) -> (Duration, usize) {
    let (tx, rx) = mpsc::sync_channel::<usize>(capacity);
    let start = Instant::now();

    let mut handles = Vec::with_capacity(PRODUCERS);
    for _ in 0..PRODUCERS {
        let tx = tx.clone();
        handles.push(thread::spawn(move || {
            for i in 0..ITEMS_PER_WORKER {
                if tx.send(i).is_err() {
                    break;
                }
            }
        }));
    }
    drop(tx);

    let mut count = 0;
    while rx.recv().is_ok() {
        count += 1;
    }
    let elapsed = start.elapsed();

    for h in handles {
        h.join().unwrap();
    }
    (elapsed, count)
}

fn mutex_contention(goroutines: usize, iterations: usize) -> Duration {
    let counter = Arc::new(Mutex::new(0usize));
    let barrier = Arc::new(Barrier::new(goroutines));

    let mut handles = Vec::with_capacity(goroutines);
    for _ in 0..goroutines {
        let counter = Arc::clone(&counter);
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            barrier.wait();
            for _ in 0..iterations {
                let mut guard = counter.lock().unwrap();
                *guard += 1;
            }
        }));
    }

    let start = Instant::now();
    for h in handles {
        h.join().unwrap();
    }
    let elapsed = start.elapsed();

    assert_eq!(*counter.lock().unwrap(), goroutines * iterations);
    elapsed
}

fn rwlock_workload(
    readers: usize,
    writers: usize,
    reads_per_reader: usize,
    writes_per_writer: usize,
) -> Duration {
    let shared = Arc::new(RwLock::new(vec![0usize; 64]));
    let mut handles = Vec::with_capacity(readers + writers);

    for _ in 0..readers {
        let shared = Arc::clone(&shared);
        handles.push(thread::spawn(move || {
            let mut local = 0usize;
            for i in 0..reads_per_reader {
                let guard = shared.read().unwrap();
                local += guard[i % guard.len()];
            }
            std::hint::black_box(local);
        }));
    }

    for id in 0..writers {
        let shared = Arc::clone(&shared);
        handles.push(thread::spawn(move || {
            for i in 0..writes_per_writer {
                let mut guard = shared.write().unwrap();
                let len = guard.len();
                guard[i % len] = id;
            }
        }));
    }

    let start = Instant::now();
    for h in handles {
        h.join().unwrap();
    }
    start.elapsed()
}

fn thread_spawn(n: usize) -> Duration {
    let counter = Arc::new(AtomicUsize::new(0));
    let start = Instant::now();

    let mut handles = Vec::with_capacity(n);
    for _ in 0..n {
        let counter = Arc::clone(&counter);
        handles.push(thread::spawn(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    let elapsed = start.elapsed();

    assert_eq!(counter.load(Ordering::Relaxed), n);
    elapsed
}

fn main() {
    println!("=== Exercise 03: performance comparison (Rust) ===");
    println!(
        "available_parallelism={}\n",
        thread::available_parallelism().map(|n| n.get()).unwrap_or(0)
    );

    println!("-- channel throughput --");
    let (elapsed, count) = channel_throughput_unbuffered();
    println!(
        "unbuffered   : {:>10?} total, {:>14.0} ops/s",
        elapsed,
        count as f64 / elapsed.as_secs_f64()
    );
    for capacity in [10usize, 1000] {
        let (elapsed, count) = channel_throughput_bounded(capacity);
        println!(
            "bounded({capacity:<4}): {:>10?} total, {:>14.0} ops/s",
            elapsed,
            count as f64 / elapsed.as_secs_f64()
        );
    }

    println!("\n-- mutex contention (8 threads x 100k) --");
    let elapsed = mutex_contention(8, 100_000);
    println!(
        "{:?} total, {:.0} ops/s",
        elapsed,
        800_000.0 / elapsed.as_secs_f64()
    );

    println!("\n-- RwLock (6 readers x 50k, 2 writers x 10k) --");
    let elapsed = rwlock_workload(6, 2, 50_000, 10_000);
    println!(
        "{:?} total, {:.0} lock ops/s",
        elapsed,
        (6.0 * 50_000.0 + 2.0 * 10_000.0) / elapsed.as_secs_f64()
    );

    println!("\n-- thread creation (10k OS threads) --");
    let elapsed = thread_spawn(10_000);
    println!(
        "{:?} total, {:.0} threads/s",
        elapsed,
        10_000.0 / elapsed.as_secs_f64()
    );

    println!("\nNote: spawning 100k OS threads (like the Go example) is not a");
    println!("fair comparison — Go's goroutines are user-space and cheap.");
    println!("For lightweight tasks in Rust use async/await + a runtime");
    println!("(Tokio) or a thread pool (rayon), not thread::spawn per task.");
}
