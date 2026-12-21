import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
// @ts-expect-error plain JavaScript module shared with build.mjs
import { featuresBlock } from "../readme-sync.mjs";

test("the Marketplace README carries the root README's Features section (run `mise run ext:build` to sync)", () => {
  const root = featuresBlock(readFileSync(new URL("../../README.md", import.meta.url), "utf8"));
  const ext = featuresBlock(readFileSync(new URL("../README.md", import.meta.url), "utf8"));
  assert.equal(ext, root);
});

test("the Features section has no relative links, which would break on the Marketplace", () => {
  const block: string = featuresBlock(readFileSync(new URL("../../README.md", import.meta.url), "utf8"));
  const links = [...block.matchAll(/\]\(([^)\s]+)\)/g)].map((m) => m[1]);
  assert.deepEqual(links.filter((l) => !/^(https?:|#)/.test(l)), []);
});
