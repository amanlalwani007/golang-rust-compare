package main

import (
	"fmt"
	"sync"
	"time"
)

// Exercise 01 — Channel buffering (Go side).
//
// Compares throughput and round-trip latency for:
//   - an unbuffered channel (rendezvous)
//   - a buffered channel with capacity 10
//   - a buffered channel with capacity 1000
//
// Run: go run ./07-exercises/exercise01-channel-buffers/go

const (
	producers = 8
	items     = 20_000
)

// produce sends items on ch from `producers` goroutines, then closes it.
// Closing is done exactly once, after every producer has returned: closing a
// channel from a goroutine that does not own it is the classic
// "send on closed channel" panic.
func produce(ch chan<- int, wg *sync.WaitGroup) {
	defer wg.Done()
	for i := 0; i < items; i++ {
		ch <- i
	}
}

// throughput measures how long it takes to send and receive
// producers*items values through a channel with the given capacity.
func throughput(capacity int) time.Duration {
	ch := make(chan int, capacity)
	var producersWG sync.WaitGroup
	consumed := make(chan int, 1)

	// Consumer: ranges until the channel is closed.
	go func() {
		count := 0
		for range ch {
			count++
		}
		consumed <- count
	}()

	start := time.Now()
	producersWG.Add(producers)
	for p := 0; p < producers; p++ {
		go produce(ch, &producersWG)
	}
	producersWG.Wait() // every producer has finished sending
	close(ch)          // safe: no sender can send anymore
	count := <-consumed
	elapsed := time.Since(start)

	if count != producers*items {
		panic(fmt.Sprintf("lost values: got %d, want %d", count, producers*items))
	}
	return elapsed
}

// pingPong measures one send + one receive round trip on a channel pair.
// A buffer of 0 means rendezvous; a buffer of 1 lets the sender run ahead by
// one message.
func pingPong(requests, responses chan int, rounds int) time.Duration {
	// Responder echoes every request.
	done := make(chan struct{})
	go func() {
		for v := range requests {
			responses <- v
		}
		close(responses)
		close(done)
	}()

	start := time.Now()
	for i := 0; i < rounds; i++ {
		requests <- i
		<-responses
	}
	close(requests)
	<-done
	return time.Since(start)
}

func main() {
	fmt.Println("=== Exercise 01: channel buffering (Go) ===")
	fmt.Printf("producers=%d items/producer=%d\n\n", producers, items)

	fmt.Println("-- throughput (send + receive) --")
	for _, capacity := range []int{0, 10, 1000} {
		elapsed := throughput(capacity)
		total := producers * items
		perOp := elapsed / time.Duration(total)
		opsPerSec := float64(total) / elapsed.Seconds()
		fmt.Printf("capacity=%4d: %8v total, %8v/op, %10.0f ops/s\n",
			capacity, elapsed, perOp, opsPerSec)
	}

	fmt.Println("\n-- round-trip latency (1 sender, 1 receiver) --")
	const rounds = 100_000
	for _, capacity := range []int{0, 1} {
		req := make(chan int, capacity)
		resp := make(chan int, capacity)
		elapsed := pingPong(req, resp, rounds)
		fmt.Printf("request cap=%d response cap=%d: %8v total, %8v/round-trip\n",
			capacity, capacity, elapsed, elapsed/time.Duration(rounds))
	}

	fmt.Println("\nNote: unbuffered means every send waits for a receiver; buffering")
	fmt.Println("decouples the two sides and usually improves throughput, at the")
	fmt.Println("cost of less immediate backpressure and more memory per channel.")
}
