use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::task::{Context, Waker};
use std::thread;
use std::time::{Duration, Instant};

// Exercise 07 — Fire-and-forget: async tasks vs OS threads (Rust side).
//
// Shows what "fire-and-forget" means in Rust:
//   1. spawn 1000 detached threads, read the counter without joining;
//   2. run 1000 async tasks through a minimal executor;
//   3. run the same work on 1000 OS threads (the expensive baseline);
//   4. a detached thread cannot outlive main — the process exits and kills it.
//
// Compile: rustc --edition 2021 -O main.rs -o fire_forget
// Run:     ./fire_forget
//
// Internals:
//   - Dropping a JoinHandle detaches the thread; the OS still runs it.
//   - Async tasks are futures, not threads. This executor polls them on the
//     current thread; nothing runs unless it is polled.
//   - Returning from main terminates the process and all threads.

const TASKS: usize = 1_000;

/// Same minimal executor as exercise 05: poll every future to completion.
fn block_on_all<F: Future<Output = ()>>(futures: Vec<F>) {
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    let mut slots: Vec<Option<Pin<Box<F>>>> =
        futures.into_iter().map(|f| Some(Box::pin(f))).collect();
    let mut remaining = slots.len();

    while remaining > 0 {
        let mut progressed = false;
        for slot in slots.iter_mut() {
            if let Some(fut) = slot {
                if fut.as_mut().poll(&mut cx).is_ready() {
                    *slot = None;
                    remaining -= 1;
                    progressed = true;
                }
            }
        }
        if !progressed {
            thread::yield_now();
        }
    }
}

async fn task(counter: Arc<AtomicUsize>) {
    counter.fetch_add(1, Ordering::Relaxed);
}

fn async_tasks() -> Duration {
    let counter = Arc::new(AtomicUsize::new(0));
    let futures: Vec<_> = (0..TASKS)
        .map(|_| task(Arc::clone(&counter)))
        .collect();

    let start = Instant::now();
    block_on_all(futures);
    let elapsed = start.elapsed();

    assert_eq!(counter.load(Ordering::Relaxed), TASKS);
    elapsed
}

fn os_threads() -> Duration {
    let counter = Arc::new(AtomicUsize::new(0));
    let start = Instant::now();

    let mut handles = Vec::with_capacity(TASKS);
    for _ in 0..TASKS {
        let counter = Arc::clone(&counter);
        handles.push(thread::spawn(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    let elapsed = start.elapsed();
    assert_eq!(counter.load(Ordering::Relaxed), TASKS);
    elapsed
}

/// Virtual memory size in KiB, read from /proc. Each OS thread reserves its
/// stack in virtual address space, so this shows the 8 MiB-per-thread cost
/// that resident memory hides.
fn vm_size_kib() -> Option<usize> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmSize:") {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

fn main() {
    println!("=== Exercise 07: fire-and-forget (Rust) ===");

    println!("\n-- 1. fire and forget: read the counter without joining --");
    let counter = Arc::new(AtomicUsize::new(0));
    for _ in 0..TASKS {
        let counter = Arc::clone(&counter);
        // JoinHandle is dropped immediately: the thread is detached.
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            counter.fetch_add(1, Ordering::Relaxed);
        });
    }
    thread::sleep(Duration::from_millis(1));
    println!(
        "after 1ms: {}/{TASKS} finished (main never joined)",
        counter.load(Ordering::Relaxed)
    );
    // The threads are still being created by the OS; give them time.
    while counter.load(Ordering::Relaxed) < TASKS {
        thread::sleep(Duration::from_millis(5));
    }
    println!(
        "later: {}/{TASKS} finished",
        counter.load(Ordering::Relaxed)
    );

    println!("\n-- 2. 1000 async tasks --");
    let before = vm_size_kib();
    let async_time = async_tasks();
    let after = vm_size_kib();
    println!(
        "completed in {async_time:?} ({:.0} tasks/s), virtual memory delta ~{}",
        TASKS as f64 / async_time.as_secs_f64(),
        delta(before, after)
    );

    println!("\n-- 3. same work on 1000 OS threads --");
    let thread_time = os_threads();
    println!(
        "completed in {thread_time:?} ({:.0} tasks/s)",
        TASKS as f64 / thread_time.as_secs_f64()
    );
    println!(
        "async/thread time ratio: {:.3}x",
        async_time.as_secs_f64() / thread_time.as_secs_f64()
    );
    println!(
        "while 1000 threads were alive, virtual memory grew by {}",
        live_thread_vm_cost(TASKS)
    );

    println!("\n-- 4. a detached thread cannot outlive main --");
    thread::spawn(|| {
        thread::sleep(Duration::from_millis(200));
        println!("this line is never printed: the process already exited");
    });
    println!("main is returning now; the detached thread is killed");

    println!("\nTakeaway: thread::spawn is a 1:1 OS thread with an 8 MiB virtual");
    println!("stack reservation; dropping the handle detaches but does not cancel.");
    println!("Async tasks are cheap futures that only progress when polled. For");
    println!("real fire-and-forget use a runtime (tokio::spawn) or a thread pool,");
    println!("and prefer structured concurrency when the work must finish.");
}

fn delta(before: Option<usize>, after: Option<usize>) -> String {
    match (before, after) {
        (Some(b), Some(a)) => format!("{} KiB", a.saturating_sub(b)),
        _ => "unknown".to_string(),
    }
}

/// Spawn `n` threads that park on a barrier, measure virtual memory while they
/// are all alive, then release them.
fn live_thread_vm_cost(n: usize) -> String {
    let barrier = Arc::new(Barrier::new(n + 1));
    let before = vm_size_kib();

    let mut handles = Vec::with_capacity(n);
    for _ in 0..n {
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            barrier.wait();
        }));
    }
    barrier.wait(); // every thread has been spawned and is parked
    let during = vm_size_kib();

    for h in handles {
        h.join().unwrap();
    }
    delta(before, during)
}
