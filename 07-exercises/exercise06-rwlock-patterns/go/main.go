package main

import (
	"fmt"
	"sync"
	"time"
)

// Exercise 06 — Read-write lock patterns (Go side).
//
// Two experiments:
//   1. concurrency: N readers hold the lock for 100 ms each. With RWMutex
//      they overlap (~100 ms total); with a plain Mutex they serialize
//      (~N * 100 ms).
//   2. throughput: a read-heavy mix of tiny critical sections, where the
//      RWMutex bookkeeping can actually cost more than it saves.
//
// Run: go run ./07-exercises/exercise06-rwlock-patterns/go
//
// Internals:
//   - RWMutex lets any number of readers in, but a writer excludes everyone.
//   - It is not re-entrant and not upgradable: calling Lock while holding
//     RLock on the same goroutine deadlocks forever.
//   - Readers arriving while a writer waits queue behind it, so writers do
//     not starve under continuous read load.

// readHold runs `readers` goroutines that each hold the read lock for
// `hold` and returns the wall time. Both RWMutex and Mutex are accepted via
// the small adapter below.
func readHold(name string, mu locker, readers int, hold time.Duration) time.Duration {
	var wg sync.WaitGroup
	start := time.Now()
	for r := 0; r < readers; r++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			mu.RLock()
			time.Sleep(hold)
			mu.RUnlock()
		}()
	}
	wg.Wait()
	elapsed := time.Since(start)
	fmt.Printf("%-8s %d readers x %v each -> %v\n", name, readers, hold, elapsed)
	return elapsed
}

type locker interface {
	Lock()
	Unlock()
	RLock()
	RUnlock()
}

// mutexAdapter maps RLock/RUnlock onto a plain Mutex so both types can run
// through the same helper. This makes the serialization explicit.
type mutexAdapter struct{ mu sync.Mutex }

func (m *mutexAdapter) Lock()    { m.mu.Lock() }
func (m *mutexAdapter) Unlock()  { m.mu.Unlock() }
func (m *mutexAdapter) RLock()   { m.mu.Lock() }
func (m *mutexAdapter) RUnlock() { m.mu.Unlock() }

func readHeavy(mu locker, readers, writers, reads, writes int) time.Duration {
	shared := make([]int, 64)
	var wg sync.WaitGroup
	start := time.Now()

	for r := 0; r < readers; r++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			local := 0
			for i := 0; i < reads; i++ {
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
			for i := 0; i < writes; i++ {
				mu.Lock()
				shared[i%len(shared)] = id
				mu.Unlock()
			}
		}(w)
	}

	wg.Wait()
	return time.Since(start)
}

func main() {
	fmt.Println("=== Exercise 06: read-write lock patterns (Go) ===")

	fmt.Println("\n-- 1. readers overlap with RWMutex, serialize with Mutex --")
	shared := &sync.RWMutex{}
	exclusive := &mutexAdapter{}
	rwHold := readHold("RWMutex", shared, 8, 100*time.Millisecond)
	muHold := readHold("Mutex", exclusive, 8, 100*time.Millisecond)
	fmt.Printf("ratio: Mutex is %.1fx slower when readers only read\n",
		float64(muHold)/float64(rwHold))

	fmt.Println("\n-- 2. read-heavy throughput with tiny critical sections --")
	rwTime := readHeavy(&sync.RWMutex{}, 8, 2, 50_000, 5_000)
	muTime := readHeavy(&mutexAdapter{}, 8, 2, 50_000, 5_000)
	fmt.Printf("RWMutex: %v\nMutex:   %v\n", rwTime, muTime)
	if rwTime < muTime {
		fmt.Printf("RWMutex is %.2fx faster here\n", float64(muTime)/float64(rwTime))
	} else {
		fmt.Printf("Mutex is %.2fx faster here (critical section too short)\n",
			float64(rwTime)/float64(muTime))
	}

	fmt.Println("\n-- 3. writer exclusivity --")
	var rw sync.RWMutex
	var wg sync.WaitGroup

	wg.Add(1)
	go func() { // writer
		defer wg.Done()
		rw.Lock()
		fmt.Println("writer: holding the write lock for 100ms")
		time.Sleep(100 * time.Millisecond)
		rw.Unlock()
	}()

	start := time.Now()
	for i := 0; i < 4; i++ {
		wg.Add(1)
		go func(id int) {
			defer wg.Done()
			rw.RLock()
			fmt.Printf("reader %d: entered after %v\n", id, time.Since(start).Round(time.Millisecond))
			rw.RUnlock()
		}(i)
	}
	wg.Wait()

	fmt.Println("\nTakeaway: RWMutex pays off when readers hold the lock long enough")
	fmt.Println("to overlap. For nanosecond critical sections a plain Mutex is")
	fmt.Println("usually faster. Never call Lock while holding RLock: it deadlocks.")
}
