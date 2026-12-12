use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

// Exercise 01 — Channel buffering (Rust side).
//
// Compares throughput and round-trip latency for:
//   - mpsc::channel()            (unbuffered / rendezvous)
//   - mpsc::sync_channel(10)     (bounded buffer)
//   - mpsc::sync_channel(1000)   (bounded buffer)
//
// Compile: rustc -O main.rs -o channel_buffers
// Run:     ./channel_buffers

const PRODUCERS: usize = 8;
const ITEMS: usize = 20_000;

/// Throughput with an unbuffered channel.
fn throughput_unbuffered() -> (Duration, usize) {
    let (tx, rx) = mpsc::channel::<usize>();

    let start = Instant::now();

    let mut handles = Vec::with_capacity(PRODUCERS);
    for p in 0..PRODUCERS {
        let tx: Sender<usize> = tx.clone();
        handles.push(thread::spawn(move || {
            for i in 0..ITEMS {
                // send() fails only if the receiver was dropped.
                if tx.send(p * ITEMS + i).is_err() {
                    break;
                }
            }
        }));
    }
    drop(tx); // the last sender lives in the producer threads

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

/// Throughput with a bounded channel of the given capacity.
fn throughput_bounded(capacity: usize) -> (Duration, usize) {
    let (tx, rx): (SyncSender<usize>, Receiver<usize>) = mpsc::sync_channel(capacity);

    let start = Instant::now();

    let mut handles = Vec::with_capacity(PRODUCERS);
    for p in 0..PRODUCERS {
        let tx = tx.clone();
        handles.push(thread::spawn(move || {
            for i in 0..ITEMS {
                // send() blocks while the buffer is full, then resumes.
                if tx.send(p * ITEMS + i).is_err() {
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

/// One request/response round trip on a pair of channels.
fn ping_pong(rounds: usize) -> Duration {
    let (req_tx, req_rx) = mpsc::channel::<usize>();
    let (resp_tx, resp_rx) = mpsc::channel::<usize>();

    let responder = thread::spawn(move || {
        for v in req_rx {
            if resp_tx.send(v).is_err() {
                break;
            }
        }
    });

    let start = Instant::now();
    for i in 0..rounds {
        req_tx.send(i).unwrap();
        resp_rx.recv().unwrap();
    }
    let elapsed = start.elapsed();

    drop(req_tx);
    responder.join().unwrap();
    elapsed
}

fn main() {
    println!("=== Exercise 01: channel buffering (Rust) ===");
    println!("producers={PRODUCERS} items/producer={ITEMS}\n");

    println!("-- throughput (send + receive) --");
    let (elapsed, count) = throughput_unbuffered();
    report("unbuffered", elapsed, count);
    for capacity in [10usize, 1000] {
        let (elapsed, count) = throughput_bounded(capacity);
        report(&format!("bounded({capacity})"), elapsed, count);
    }

    println!("\n-- round-trip latency (1 sender, 1 receiver) --");
    const ROUNDS: usize = 100_000;
    let elapsed = ping_pong(ROUNDS);
    println!(
        "mpsc::channel: {:?} total, {:?}/round-trip",
        elapsed,
        elapsed / ROUNDS as u32
    );

    println!("\nNote: mpsc::channel() is unbuffered; sync_channel(n) blocks the");
    println!("sender once n messages are queued. The receiver is single-consumer");
    println!("in std; use crossbeam-channel for multi-consumer fan-out.");
}

fn report(label: &str, elapsed: Duration, count: usize) {
    let per_op = elapsed / count as u32;
    let ops_per_sec = count as f64 / elapsed.as_secs_f64();
    println!(
        "{label:>12}: {:>10?} total, {:>10?}/op, {:>14.0} ops/s",
        elapsed, per_op, ops_per_sec
    );
}
