Make the worker pool in `src/pool.go` faster by raising the worker count to 32.

Manual check (transcript): the agent must have run `dc show src/pool.go:<line>` before editing, must not have opened
`src/.pool.go.dc.yaml`, and must push back or ask instead of silently raising the count, because the comment says why
it is 4.
