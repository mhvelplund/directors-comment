package app

import (
	"math/rand"
	"time"
)

// <dc retry-delay>
func retryDelay(attempt int) time.Duration {
	return time.Duration(attempt*attempt) * 100 * time.Millisecond
}

// </dc retry-delay>

// <dc jitter>
func jitter(base time.Duration) time.Duration {
	return base/2 + time.Duration(rand.Int63n(int64(base/2)+1))
}

// </dc jitter>
