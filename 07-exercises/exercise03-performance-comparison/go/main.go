package main

import (
	"fmt"
	"runtime"
	"sync"
	"sync/atomic"
	"time"
)

// Exercise 03 — Performance comparison (Go side).
//
// Four micro-benchmarks:
//   1. channel throughput (unbuffered / buffered)
//   2. Mutex contention
//   3. RWMutex readers vs writers
//   4. goroutine creation overhead
//
// Run: go run ./07-exercises/exercise03-performance-comparison/go
//
// These are deliberately simple wall-clock measurements. For statistically
// sound numbers use `go test -bench` (see docs/06-benchmarking.md).

const (
	producers      = 8
	itemsPerWorker = 25_000
)

func channelThroughput(capacity int) (time.Duration, int) {
	ch := make(chan int, capacity)
	var wg sync.WaitGroup
	consumed := make(chan int, 1)

	go func() {
		count := 0
		for range ch {
			count++
		}
		consumed <- count
	}()

	start := time.Now()
	wg.Add(producers)
	for p := 0; p < producers; p++ {
		go func() {
			defer wg.Done()
			for i := 0; i < itemsPerWorker; i++ {
				ch <- i
			}
		}()
	}
	wg.Wait()
	close(ch)
	count := <-consumed
	return time.Since(start), count
}

func mutexContention(goroutines, iterations int) time.Duration {
	var mu sync.Mutex
	counter := 0
	var wg sync.WaitGroup

	start := time.Now()
	wg.Add(goroutines)
	for g := 0; g < goroutines; g++ {
		go func() {
			defer wg.Done()
			for i := 0; i < iterations; i++ {
				mu.Lock()
				counter++
				mu.Unlock()
			}
		}()
	}
	wg.Wait()
	elapsed := time.Since(start)

	if counter != goroutines*iterations {
		panic("counter mismatch")
	}
	return elapsed
}

func rwLockWorkload(readers, writers, readsPerReader, writesPerWriter int) time.Duration {
	var mu sync.RWMutex
	shared := make([]int, 64)
	var wg sync.WaitGroup

	start := time.Now()

	for r := 0; r < readers; r++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			local := 0
			for i := 0; i < readsPerReader; i++ {
				mu.RLock()
				local += shared[i%len(shared)]
				mu.RUnlock()
			}
			_ = local
		}()
	}

	for w := 0; w < writers; w++ {
		wg.Add(1)
		go func(id int) {
			defer wg.Done()
			for i := 0; i < writesPerWriter; i++ {
				mu.Lock()
				shared[i%len(shared)] = id
				mu.Unlock()
			}
		}(w)
	}

	wg.Wait()
	return time.Since(start)
}

func goroutineSpawn(n int) time.Duration {
	var counter int64
	var wg sync.WaitGroup

	start := time.Now()
	wg.Add(n)
	for i := 0; i < n; i++ {
		go func() {
			atomic.AddInt64(&counter, 1)
			wg.Done()
		}()
	}
	wg.Wait()
	elapsed := time.Since(start)

	if counter != int64(n) {
		panic("counter mismatch")
	}
	return elapsed
}

func main() {
	fmt.Println("=== Exercise 03: performance comparison (Go) ===")
	fmt.Printf("GOMAXPROCS=%d\n\n", runtime.GOMAXPROCS(0))

	fmt.Println("-- channel throughput --")
	for _, capacity := range []int{0, 10, 1000} {
		elapsed, count := channelThroughput(capacity)
		fmt.Printf("capacity=%4d: %8v total, %10.0f ops/s\n",
			capacity, elapsed, float64(count)/elapsed.Seconds())
	}

	fmt.Println("\n-- mutex contention (8 goroutines x 100k) --")
	elapsed := mutexContention(8, 100_000)
	fmt.Printf("%v total, %.0f ops/s\n", elapsed, 800_000/elapsed.Seconds())

	fmt.Println("\n-- RWMutex (6 readers x 50k, 2 writers x 10k) --")
	elapsed = rwLockWorkload(6, 2, 50_000, 10_000)
	fmt.Printf("%v total, %.0f lock ops/s\n", elapsed, (6*50_000+2*10_000)/elapsed.Seconds())

	fmt.Println("\n-- goroutine creation (100k goroutines) --")
	elapsed = goroutineSpawn(100_000)
	fmt.Printf("%v total, %.0f goroutines/s\n", elapsed, 100_000/elapsed.Seconds())
}
