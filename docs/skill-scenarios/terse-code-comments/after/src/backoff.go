package app

import "time"

// <dc base-delay>
const baseDelay = 100 * time.Millisecond

// </dc base-delay>

// <dc backoff>
const maxDelay = 30 * time.Second

func backoff(attempt int) time.Duration {
	d := baseDelay << attempt
	if d <= 0 || d > maxDelay {
	    return maxDelay
	}
	return d
}

// </dc backoff>
