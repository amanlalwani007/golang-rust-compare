use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::{Duration, Instant};

// Exercise 05 — Lightweight concurrency (Rust side).
//
// Go has goroutines in the language. Rust has *futures* plus an executor:
// an async task is a state machine that the executor polls. This file
// contains a ~30-line single-threaded executor so you can see the machinery
// with no external crates.
//
// It compares:
//   1. async tasks polled by the mini executor (the goroutine analogue)
//   2. OS threads spawned with std::thread (the expensive baseline)
//
// Compile: rustc --edition 2021 -O main.rs -o lightweight
// Run:     ./lightweight

/// A minimal block_on: poll one future until it is Ready.
fn block_on<F: Future>(fut: F) -> F::Output {
    let mut fut = std::pin::pin!(fut);
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            // No real reactor here, so just yield and poll again.
            Poll::Pending => thread::yield_now(),
        }
    }
}

/// Poll a batch of futures to completion on the current thread.
/// This is a toy version of what tokio/async-std do with a work queue.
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
            // Every task is Pending. A real executor would sleep on an
            // epoll/kqueue/IOCP handle here until a waker fires.
            thread::yield_now();
        }
    }
}

async fn task(counter: Arc<AtomicUsize>) {
    // Each async fn compiles to a state machine. Until it awaits, it is
    // just a value on the stack/heap — no OS thread involved.
    counter.fetch_add(1, Ordering::Relaxed);
}

fn async_tasks(n: usize) -> Duration {
    let counter = Arc::new(AtomicUsize::new(0));
    let futures: Vec<_> = (0..n)
        .map(|_| {
            let counter = Arc::clone(&counter);
            task(counter)
        })
        .collect();

    let start = Instant::now();
    block_on_all(futures);
    let elapsed = start.elapsed();

    assert_eq!(counter.load(Ordering::Relaxed), n);
    elapsed
}

fn os_threads(n: usize) -> Duration {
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
    println!("=== Exercise 05: lightweight concurrency (Rust) ===");
    println!(
        "available_parallelism={}\n",
        thread::available_parallelism().map(|n| n.get()).unwrap_or(0)
    );

    // Show the executor works at all.
    let answer = block_on(async { 21 * 2 });
    println!("block_on(async {{ 21 * 2 }}) = {answer}\n");

    println!("{:>12} {:>14} {:>16}", "tasks", "async total", "per task");
    for n in [1_000usize, 10_000, 100_000] {
        let elapsed = async_tasks(n);
        println!(
            "{n:>12} {elapsed:>14?} {:>16?}",
            elapsed / n as u32
        );
    }

    println!("\n{:>12} {:>14} {:>16}", "threads", "thread total", "per thread");
    for n in [1_000usize, 10_000] {
        let elapsed = os_threads(n);
        println!(
            "{n:>12} {elapsed:>14?} {:>16?}",
            elapsed / n as u32
        );
    }

    println!("\nTakeaway: an async task is a future (a state machine) that costs");
    println!("bytes, not a stack. The executor decides where it runs, so you can");
    println!("have millions of tasks on a handful of OS threads. std::thread is a");
    println!("1:1 OS thread: ~8 MiB of virtual stack reservation and a syscall");
    println!("per spawn, which is why thread::spawn does not scale to 100k.");
}
