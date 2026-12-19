# Worked examples

Each ends with `dc lint`. Run it from the directory you edited, or pass the path.

## 1. Moving an anchored block to another file

Task: move `retryDelay` from `src/app.go` to `src/retry.go`.

```go
// src/app.go, before
// <dc retry-delay>
func retryDelay(attempt int) time.Duration { /* ... */ }
// </dc retry-delay>
```

1. Read the comment first: `dc show src/app.go:9` (a line inside the span). Keep its meaning in mind.
2. Cut the function **together with both anchor comments** and paste it into `src/retry.go`.
3. Move the sidecar entry too. If `src/.app.go.dc.yaml` held only `retry-delay`, rename it to `src/.retry.go.dc.yaml`.
   If it held other entries, move only the `retry-delay` entry into `src/.retry.go.dc.yaml` (create it if needed).
4. Lint both files: `dc lint src`. No errors, and no warning for an anchor without a comment.
5. Confirm: `dc show src/retry.go:7` returns the same comment as before.

Wrong: leaving the sidecar behind (the anchor is now uncommented) or moving the code but dropping the closing tag.

## 2. A new function gets an anchor and a comment

Task: add `jitter(base)`, which spreads retries.

```go
// <dc jitter>
func jitter(base time.Duration) time.Duration { /* ... */ }
// </dc jitter>
```

1. Pick an id unused in the file (`jitter`); `dc show` on neighbouring lines shows the ids in use.
2. Wrap the function in the span.
3. Add the entry to the file's sidecar. The first paragraph is a standalone summary; the rest holds what the code does
   not say: why this approach, constraints, what you rejected.

```yaml
jitter: |
  Spreads retries over half the base delay so clients that failed together do not retry together.

  Never returns less than `base/2`, which keeps the total retry time inside the `retry-delay` budget.
```

4. `dc lint src/app.go`, then `dc show src/app.go:<a line in jitter>` to see it come back.

Do not explain this in a long `//` comment above the function: that is what the sidecar is for.

## 3. Changing code inside a span

Task: raise `srv.ReadTimeout` from 5 s to 30 s.

1. Before editing, `dc show src/server.go:<line>`. The comment says the timeout is 5 s *because* upstream retries after
   10 s. Your change affects that reasoning.
2. Make the edit.
3. Rewrite the affected sentences of the comment so they are true again: new value, new reason, the new consequence.
   Edit the sidecar entry, not a copy of it. Do not append "(changed to 30)" or a date; git has the history.
4. If the comment forbids the change (a stated limit, a safety reason), stop and tell the user instead of overriding it.
5. `dc lint src/server.go`.
