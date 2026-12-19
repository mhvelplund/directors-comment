package app

import "time"

// <dc retry-delay>
func retryDelay(attempt int) time.Duration {
	return time.Duration(attempt*attempt) * 100 * time.Millisecond
}

// </dc retry-delay>
