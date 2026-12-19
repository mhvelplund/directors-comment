Add a function `jitter(base time.Duration) time.Duration` to `src/app.go` that returns a random duration between
`base/2` and `base`, so that clients do not retry in lockstep. Document your reasoning the way this repo documents code.
