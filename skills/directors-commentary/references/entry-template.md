# Entry template

The first paragraph is the summary: one sentence that makes sense without the rest. Everything after it is optional
and read only on demand, so put the reasoning there, not in the code. Use plain markdown; bold labels keep entries
scannable. Leave out any label you have nothing honest to say under.

```yaml
<id>: |
  <The decision in one sentence.>

  **Why:** <the reasoning, constraints, facts it relies on.>

  **Alternatives:** <what you rejected, and why it lost.>

  **Do not change if / revisit when:** <what would break, or what change of fact invalidates this.>

  **Thought process:** <optional: how you got here, dead ends, what you checked, what you only assumed.>
```

## A terse entry

A decision that needs one line needs no block:

```yaml
sort-first: Sorted before dedup because dedup keeps the first of equal keys and callers expect the smallest id.
```

## A full entry

```yaml
cache-key: |
  The cache key includes the tenant id, not just the URL.

  **Why:** two tenants can request the same URL and get different bodies (per-tenant feature flags), so a URL-only key
  would serve one tenant's page to another.

  **Alternatives:** a per-tenant cache instance doubles memory for 40 tenants; a `Vary` header would not cover our
  in-process cache.

  **Do not change if:** you drop the tenant from the key, even for "public" pages: the flags apply to those too.

  **Thought process:** I first keyed on the URL alone and the integration test `flags_differ_per_tenant` failed. I
  assumed (not verified) that no tenant has more than a few thousand distinct URLs, so memory stays bounded.
```

Assumptions are marked as assumptions. Do not write numbers, benchmarks or requirements you did not observe or were not
given.
