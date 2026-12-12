package main

import (
	"fmt"
	"os"
	"runtime"
	"sync"
	"sync/atomic"
	"time"
)

// Exercise 07 — Fire-and-forget goroutines (Go side).
//
// Shows what "fire-and-forget" really means:
//   1. launch 1000 goroutines and don't wait — the counter is only partly
//      incremented at first, then catches up as the scheduler runs them;
//   2. a goroutine that outlives main is killed when main returns;
//   3. completion time and heap cost for 1000 unbounded goroutines;
//   4. the same work through a semaphore-bounded pool (backpressure).
//
// Run: go run ./07-exercises/exercise07-fire-and-forget/go
//
// Internals:
//   - `go f()` puts a new `g` on the local run queue (or steals work later).
//     Nothing waits for it unless you add a WaitGroup/channel.
//   - When main returns, the runtime exits the process. Detached goroutines
//     do not get to finish — there is no "join all" on shutdown.
//   - Unbounded fire-and-forget lets a slow dependency turn into unbounded
//     memory growth; a bounded channel used as a semaphore restores
//     backpressure.

const tasks = 1_000

// work simulates a short task with a tiny sleep so overlap is visible.
func work(id int) {
	time.Sleep(time.Duration(id%10) * time.Millisecond)
}

// unbounded launches `tasks` goroutines with no limit on how many run at once.
func unbounded() (time.Duration, uint64) {
	var done atomic.Int64
	var wg sync.WaitGroup

	runtime.GC()
	var before runtime.MemStats
	runtime.ReadMemStats(&before)

	start := time.Now()
	wg.Add(tasks)
	for i := 0; i < tasks; i++ {
		go func(id int) {
			defer wg.Done()
			work(id)
			done.Add(1)
		}(i)
	}
	wg.Wait()
	elapsed := time.Since(start)

	var after runtime.MemStats
	runtime.ReadMemStats(&after)
	if done.Load() != tasks {
		panic("lost tasks")
	}
	var heap uint64
	if after.HeapAlloc > before.HeapAlloc {
		heap = after.HeapAlloc - before.HeapAlloc
	}
	return elapsed, heap
}

// bounded runs the same tasks but at most `limit` in flight at once.
func bounded(limit int) time.Duration {
	sem := make(chan struct{}, limit)
	var wg sync.WaitGroup

	start := time.Now()
	wg.Add(tasks)
	for i := 0; i < tasks; i++ {
		sem <- struct{}{} // acquire a slot (blocks at capacity: backpressure)
		go func(id int) {
			defer wg.Done()
			defer func() { <-sem }()
			work(id)
		}(i)
	}
	wg.Wait()
	return time.Since(start)
}

func main() {
	fmt.Println("=== Exercise 07: fire-and-forget (Go) ===")

	fmt.Println("\n-- 1. fire and forget: read the counter without waiting --")
	var counter atomic.Int64
	for i := 0; i < tasks; i++ {
		go func(id int) {
			work(id)
			counter.Add(1)
		}(i)
	}
	time.Sleep(time.Millisecond)
	fmt.Printf("after 1ms: %d/%d finished (main never waited)\n", counter.Load(), tasks)
	time.Sleep(50 * time.Millisecond)
	fmt.Printf("after 51ms: %d/%d finished\n", counter.Load(), tasks)

	fmt.Println("\n-- 2. 1000 unbounded goroutines --")
	elapsed, heap := unbounded()
	fmt.Printf("completed in %v (%.0f tasks/s), heap delta ~%s\n",
		elapsed, tasks/elapsed.Seconds(), humanBytes(heap))

	fmt.Println("\n-- 3. same work, bounded to 16 in flight --")
	elapsedBounded := bounded(16)
	fmt.Printf("completed in %v (%.0f tasks/s)\n",
		elapsedBounded, tasks/elapsedBounded.Seconds())
	fmt.Printf("bounded/unbounded time ratio: %.2fx (backpressure has a cost)\n",
		float64(elapsedBounded)/float64(elapsed))

	fmt.Println("\n-- 4. a goroutine cannot outlive main --")
	go func() {
		time.Sleep(200 * time.Millisecond)
		fmt.Println("this line is never printed: main already returned")
	}()
	fmt.Println("main is exiting now; the detached goroutine above is killed")

	fmt.Println("\nTakeaway: `go f()` is not a queue — it is a new runnable task with")
	fmt.Println("no lifetime tied to main. For background work that must survive")
	fmt.Println("shutdown, use a worker pool plus a shutdown signal (context).")
	fmt.Println("Unbounded spawning is fine for tiny CPU work, dangerous for I/O.")
	os.Exit(0)
}

func humanBytes(b uint64) string {
	const unit = 1024
	if b < unit {
		return fmt.Sprintf("%d B", b)
	}
	div, exp := uint64(unit), 0
	for n := b / unit; n >= unit; n /= unit {
		div *= unit
		exp++
	}
	return fmt.Sprintf("%.1f %ciB", float64(b)/float64(div), "KMGTPE"[exp])
}
