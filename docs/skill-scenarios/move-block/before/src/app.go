package app

import "time"

func Serve() {
	_ = retryDelay(3)
}

// <dc retry-delay>
func retryDelay(attempt int) time.Duration {
	return time.Duration(attempt*attempt) * 100 * time.Millisecond
}

// </dc retry-delay>
