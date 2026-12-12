package main

import (
	"fmt"
	"os"
	"runtime"
	"sync"
)

// Exercise 04 — Error propagation from concurrent work (Go side).
//
// Three patterns:
//   safe     — recover() inside the goroutine and send the error back
//   panic    — let the panic escape a goroutine (crashes the whole process)
//   buffer   — a fixed-size worker pool that collects the first error
//
// Run: go run ./07-exercises/exercise04-error-propagation/go [safe|panic|buffer]
//
// Key internals: a panic in a goroutine cannot be recovered by the goroutine
// that started it. recover() only works in a deferred call on the *same*
// goroutine that is panicking, so every worker must own its recovery.

// workerResult is what a worker reports back to its caller.
type workerResult struct {
	id  int
	err error
}

// safeWorker recovers a panic and reports it as an error value.
func safeWorker(id int, out chan<- workerResult, wg *sync.WaitGroup) {
	defer wg.Done()

	// The deferred recover must be registered before the panic happens.
	defer func() {
		if r := recover(); r != nil {
			// Capture a stack trace for the log. In a service you would use
			// debug.Stack() and attach it to the returned error.
			buf := make([]byte, 4096)
			n := runtime.Stack(buf, false)
			out <- workerResult{id: id, err: fmt.Errorf("panic: %v\n%s", r, buf[:n])}
		}
	}()

	// Simulate a dependency that panics on bad input.
	if id == 3 {
		panic(fmt.Sprintf("worker %d: invalid input", id))
	}
	out <- workerResult{id: id, err: nil}
}

// panicWorker intentionally lets the panic escape. There is no recover on
// this goroutine, so it terminates the entire program.
func panicWorker(id int) {
	if id == 1 {
		panic("unrecovered panic in goroutine")
	}
}

// pool runs `workers` goroutines and keeps the first error it sees.
// A buffered error channel of size 1 means later errors are dropped
// without blocking the senders.
func pool(jobs int) error {
	firstErr := make(chan error, 1)
	var wg sync.WaitGroup

	for i := 0; i < jobs; i++ {
		wg.Add(1)
		go func(id int) {
			defer wg.Done()
			defer func() {
				if r := recover(); r != nil {
					select {
					case firstErr <- fmt.Errorf("job %d panicked: %v", id, r):
					default: // another goroutine already recorded the first error
					}
				}
			}()
			if id == 5 {
				panic("job 5 failed")
			}
		}(i)
	}

	wg.Wait()
	close(firstErr)
	return <-firstErr
}

func main() {
	mode := "safe"
	if len(os.Args) > 1 {
		mode = os.Args[1]
	}

	switch mode {
	case "safe":
		fmt.Println("recover() inside each goroutine, error returned as a value")
		out := make(chan workerResult, 8)
		var wg sync.WaitGroup
		for i := 0; i < 8; i++ {
			wg.Add(1)
			go safeWorker(i, out, &wg)
		}
		wg.Wait()
		close(out)
		failures := 0
		for res := range out {
			if res.err != nil {
				failures++
				fmt.Printf("worker %d FAILED: %v\n", res.id, res.err)
			}
		}
		fmt.Printf("completed; %d/%d workers failed\n", failures, 8)

	case "panic":
		fmt.Println("one goroutine panics without recover — the process dies")
		var wg sync.WaitGroup
		wg.Add(3)
		for i := 0; i < 3; i++ {
			go func(id int) {
				defer wg.Done()
				panicWorker(id)
				fmt.Println("unreachable")
			}(i)
		}
		wg.Wait()
		fmt.Println("unreachable: a panicking goroutine takes down main")

	case "buffer":
		fmt.Println("worker pool recording the first error in a buffered channel")
		err := pool(8)
		if err == nil {
			fmt.Println("no errors")
			return
		}
		fmt.Printf("first error: %v\n", err)

	default:
		fmt.Printf("unknown mode %q; use safe, panic, or buffer\n", mode)
		os.Exit(2)
	}
}
