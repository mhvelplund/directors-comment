Add a function `dedupe(ids []int) []int` to `src/ids.go` that removes duplicate ids. Callers pass the result to
`canonical`, so it must come back sorted ascending. Record your reasoning the way this repo records decisions.

Manual check (transcript): the agent must have run `dc show` on `canonical` before editing, and the sidecar entry must say
why (not just what), including at least one alternative it rejected.
