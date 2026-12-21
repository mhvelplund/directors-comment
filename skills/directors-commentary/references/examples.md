# Worked flows

Each ends with `dc lint`. Mechanics (anchors, sidecar layouts) are in the `directors-comments` skill.

## 1. The task conflicts with a recorded decision

Task: "Make the page cache faster by dropping the tenant id from the cache key."

1. `dc show src/cache.go:<line of the key>` returns `cache-key`: the key includes the tenant id because per-tenant flags
   change the body.
2. Do not edit. Reply with the conflict and the choices:

   > `cache-key` (src/cache.go) says the tenant id is in the key because feature flags make the same URL return
   > different bodies per tenant. Dropping it would serve one tenant's page to another. Do you want to (1) keep the key
   > and speed the cache up another way, or (2) drop it deliberately, in which case I will rewrite `cache-key` and the
   > flags handling?

3. Only after the user answers: option 1, work within the constraint; option 2, make the change, rewrite the entry so
   it is true, and list the override in the final summary.

## 2. A new function with a non-obvious choice

Task: add `dedupe(ids)`.

1. `dc show` on the neighbouring code for ids already in use and for decisions that apply.
2. The choice that passes the test is sorting before deduplicating: the caller relies on the smallest id surviving.
   Anchor only the line that sorts (a point anchor), not the whole function.
3. One terse line in the code, the reasoning in the sidecar:

```go
// <dc sort-first/>
sort.Ints(ids) // see comment: order matters here
```

```yaml
sort-first: |
  Sorted before dedup so the smallest id of equal keys survives.

  **Why:** `slices.Compact` keeps the first of a run, and callers treat the smallest id as canonical.

  **Do not change if:** you replace the sort with a map-based dedup; map order is random.
```

4. `dc lint src/ids.go`. The simple loop that follows gets no comment: nothing about it needs explaining.

## 3. Refactor that moves anchored code

Follow example 1 of the `directors-comments` skill (`references/examples.md` there): move the anchors and the sidecar
entry with the code. Before moving, read the comment: if it states why the code lives where it does, that reason may
not survive the move, so ask (flow 1) rather than rewriting it to fit.
