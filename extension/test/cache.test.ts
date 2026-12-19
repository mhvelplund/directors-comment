import assert from "node:assert/strict";
import { test } from "node:test";
import { Cache, debounce } from "../src/cache.ts";

test("evicts the least recently used entry", () => {
  const c = new Cache<number>(2);
  c.set("a", 1);
  c.set("b", 2);
  c.get("a");
  c.set("c", 3);
  assert.equal(c.get("b"), undefined);
  assert.equal(c.get("a"), 1);
});

test("deletePrefix drops one document", () => {
  const c = new Cache<number>();
  c.set("u1\n1", 1);
  c.set("u2\n1", 2);
  c.deletePrefix("u1");
  assert.equal(c.get("u1\n1"), undefined);
  assert.equal(c.get("u2\n1"), 2);
});

test("debounce runs once after the last call", async () => {
  let n = 0;
  const f = debounce(() => n++, () => 20);
  f();
  f();
  f();
  await new Promise((r) => setTimeout(r, 80));
  assert.equal(n, 1);
});
