Add `backoff(attempt int) time.Duration` to `src/backoff.go`: it doubles `baseDelay` on every attempt and never returns
more than 30 seconds, because the upstream closes idle connections after 30 seconds, so a longer wait would reconnect
anyway. Record why the way this repo records decisions, and keep comments in the code itself to one short line.
