import assert from "node:assert/strict";
import { test } from "node:test";
import type { ShowResult } from "../src/dc.ts";
import { renderHover, renderPanel } from "../src/render.ts";

const base = { schemaVersion: 1, file: "f", line: 3, warnings: [] };
const c = (over: object) => ({ id: "x", kind: "span" as const, startLine: 1, endLine: 5, summary: "s", comment: "Hello *you*", source: ".f.dc.yaml", ...over });

test("panel renders markdown and escapes raw HTML", () => {
  const r: ShowResult = { ...base, comments: [c({ comment: "Hello *you* <script>alert(1)</script>" })] };
  const html = renderPanel(r);
  assert.match(html, /<em>you<\/em>/);
  assert.ok(!html.includes("<script>"));
  assert.match(html, /&lt;script&gt;/);
});

test("panel shows uncommented anchors, warnings and empty states", () => {
  assert.match(renderPanel({ ...base, comments: [c({ comment: null, source: null })] }), /No comment in any sidecar/);
  assert.match(renderPanel({ ...base, comments: [], warnings: ["fallback <b>"] }), /warn.*fallback &lt;b&gt;/s);
  assert.match(renderPanel({ ...base, comments: [] }), /No comments cover line 3/);
  assert.match(renderPanel(null), /Move the cursor/);
});

test("hover is null without comments, else lists every comment", () => {
  assert.equal(renderHover({ ...base, comments: [] }), null);
  const h = renderHover({ ...base, comments: [c({ id: "a" }), c({ id: "b", kind: "point", startLine: 3, endLine: 3 })] })!;
  assert.match(h, /\*\*a\*\* \(span, lines 1\u20135\)/);
  assert.match(h, /\*\*b\*\* \(point, line 3\)/);
});

test("panel offers the download link for a missing delegate", () => {
  const info = { name: "dc-rust", language: "rust", version: "1.0.0", asset: "a", url: "u" };
  const html = renderPanel({ ...base, comments: [], warnings: ["not read"], downloadableDelegate: info });
  assert.match(html, /<a class="button" href="command:dc\.installDelegate\?%5B%22dc-rust%22%5D">Download dc-rust<\/a>/);
  assert.doesNotMatch(renderPanel({ ...base, comments: [] }), /command:/);
});

test("panel shows the sidecar as a button that opens that comment, escaped", () => {
  const html = renderPanel({ ...base, comments: [c({ id: "a-1", source: "d/<x>.dc.yaml" })] });
  assert.match(html, /<a class="button"[^>]*href="command:dc\.openComment\?%5B%22a-1%22%5D">d\/&lt;x&gt;\.dc\.yaml<\/a>/);
  assert.doesNotMatch(renderPanel({ ...base, comments: [c({ comment: null, source: null })] }), /command:/);
});

test("panel does not let a comment's markdown add HTML or script links", () => {
  const html = renderPanel({ ...base, comments: [c({ comment: "<img src=x onerror=alert(1)> [x](javascript:alert(1))" })] });
  assert.doesNotMatch(html, /<img/);
  assert.doesNotMatch(html, /href="javascript:/);
});
