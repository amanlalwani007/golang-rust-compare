package main

import (
	"fmt"
	"os"
	"sync"
	"time"
)

// Exercise 02 — Deadlock patterns (Go side).
//
// Usage:
//   go run ./07-exercises/exercise02-deadlock-patterns/go safe
//   go run ./07-exercises/exercise02-deadlock-patterns/go trylock
//   go run ./07-exercises/exercise02-deadlock-patterns/go deadlock
//
// "safe" uses a global lock order (A then B) and always completes.
// "trylock" releases the first lock when the second cannot be acquired.
// "deadlock" deliberately acquires in opposite order: it hangs, and a
// watchdog reports the deadlock instead of waiting forever.

// safeAcquire locks A then B, in that order, from every goroutine.
func safeAcquire(a, b *sync.Mutex, wg *sync.WaitGroup) {
	defer wg.Done()
	a.Lock()
	defer a.Unlock()
	// Simulate work while holding the first lock. Without a consistent
	// order, this sleep is exactly what makes the deadlock likely.
	time.Sleep(10 * time.Millisecond)
	b.Lock()
	defer b.Unlock()
}

// tryAcquire avoids deadlock by never blocking on the second lock.
// It releases the first lock and retries with backoff instead.
func tryAcquire(a, b *sync.Mutex, id int, wg *sync.WaitGroup) {
	defer wg.Done()
	for attempt := 0; attempt < 10; attempt++ {
		if !a.TryLock() {
			time.Sleep(time.Duration(attempt+1) * 2 * time.Millisecond)
			continue
		}
		if b.TryLock() {
			// Both acquired: do the critical work.
			b.Unlock()
			a.Unlock()
			fmt.Printf("goroutine %d: acquired both locks on attempt %d\n", id, attempt+1)
			return
		}
		// Could not get B; release A so the other goroutine can progress.
		a.Unlock()
		time.Sleep(time.Duration(attempt+1) * 2 * time.Millisecond)
	}
	fmt.Printf("goroutine %d: gave up after 10 attempts\n", id)
}

func main() {
	mode := "safe"
	if len(os.Args) > 1 {
		mode = os.Args[1]
	}

	var a, b sync.Mutex

	switch mode {
	case "safe":
		fmt.Println("lock ordering: every goroutine takes A then B")
		var wg sync.WaitGroup
		wg.Add(2)
		go safeAcquire(&a, &b, &wg)
		go func() {
			defer wg.Done()
			// Same order as above: A first, then B.
			a.Lock()
			defer a.Unlock()
			time.Sleep(10 * time.Millisecond)
			b.Lock()
			defer b.Unlock()
		}()
		wg.Wait()
		fmt.Println("completed without deadlock")

	case "trylock":
		fmt.Println("try_lock: never block on the second lock")
		var wg sync.WaitGroup
		wg.Add(2)
		go tryAcquire(&a, &b, 1, &wg)
		go tryAcquire(&b, &a, 2, &wg) // opposite order on purpose
		wg.Wait()
		fmt.Println("completed without deadlock")

	case "deadlock":
		fmt.Println("acquiring A then B in one goroutine, B then A in the other")
		go func() {
			a.Lock()
			time.Sleep(50 * time.Millisecond)
			b.Lock() // waits for the other goroutine forever
			b.Unlock()
			a.Unlock()
		}()
		go func() {
			b.Lock()
			time.Sleep(50 * time.Millisecond)
			a.Lock() // waits for the first goroutine forever
			a.Unlock()
			b.Unlock()
		}()

		// Watchdog: if both locks are still held after 500ms, nobody made
		// progress. A real service would emit a stack dump here
		// (runtime.Stack / SIGQUIT) and restart the process.
		time.Sleep(500 * time.Millisecond)
		if a.TryLock() == false && b.TryLock() == false {
			fmt.Println("DEADLOCK: both mutexes are still held after 500ms")
			os.Exit(1)
		}
		fmt.Println("no deadlock detected (unexpected)")

	default:
		fmt.Printf("unknown mode %q; use safe, trylock, or deadlock\n", mode)
		os.Exit(2)
	}
}
