package main

import (
	"fmt"
	"runtime"
	"sync"
	"sync/atomic"
	"time"
)

// Exercise 05 — Lightweight concurrency (Go side).
//
// Spawns increasing numbers of goroutines, each doing a tiny amount of work,
// and reports wall time plus heap growth. Go goroutines start with a 2 KiB
// stack that grows on demand, so 100k+ of them are cheap.
//
// Run: go run ./07-exercises/exercise05-lightweight/go
//
// Internals:
//   - Each goroutine is a `g` struct scheduled by the GMP scheduler onto a
//     small pool of OS threads (M), not one thread per goroutine.
//   - runtime.MemStats.HeapAlloc shows the heap cost of live goroutine state
//     and the work they touch.
//   - GOMAXPROCS caps how many Ms execute Go code simultaneously.

func run(n int) (time.Duration, uint64) {
	var counter atomic.Int64
	var wg sync.WaitGroup

	// Force a GC before the measurement so HeapAlloc reflects this run.
	runtime.GC()
	var before runtime.MemStats
	runtime.ReadMemStats(&before)

	start := time.Now()
	wg.Add(n)
	for i := 0; i < n; i++ {
		go func() {
			defer wg.Done()
			counter.Add(1)
		}()
	}
	wg.Wait()
	elapsed := time.Since(start)

	var after runtime.MemStats
	runtime.ReadMemStats(&after)

	if got := counter.Load(); got != int64(n) {
		panic(fmt.Sprintf("counter=%d want %d", got, n))
	}
	if after.HeapAlloc > before.HeapAlloc {
		return elapsed, after.HeapAlloc - before.HeapAlloc
	}
	return elapsed, 0
}

func main() {
	fmt.Println("=== Exercise 05: lightweight concurrency (Go) ===")
	fmt.Printf("GOMAXPROCS=%d GOMAXPROCS(0) limits OS threads running Go code\n\n", runtime.GOMAXPROCS(0))
	fmt.Printf("%12s %12s %14s %14s\n", "goroutines", "total", "per g", "heap delta")

	for _, n := range []int{1_000, 10_000, 100_000} {
		elapsed, heap := run(n)
		fmt.Printf("%12d %12v %14v %14s\n",
			n, elapsed, elapsed/time.Duration(n), humanBytes(heap))
	}

	fmt.Println("\nTakeaway: creating a goroutine costs roughly 1-2 KiB of stack plus")
	fmt.Println("a small `g` header, and scheduling happens in user space. That is")
	fmt.Println("why go func() scales to millions where OS threads stall in the")
	fmt.Println("10k range (each thread reserves 1-8 MiB of virtual address space).")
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
