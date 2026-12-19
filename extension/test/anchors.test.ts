import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { applyInsertions, commentLine, delimitersFor, generateId, ID_PATTERN, planInsertion } from "../src/anchors.ts";
import { lintBuffer } from "../src/dc.ts";

const slash = delimitersFor("go")!;

test("generated ids are valid anchor ids", () => {
  for (let i = 0; i < 100; i++) assert.match(generateId(), ID_PATTERN);
  assert.equal(generateId(() => 0), "aaaaaaaa");
});

test("point anchor goes above the cursor line with its indent", () => {
  const lines = ["func f() {", "\tx := 1", "}"];
  const plan = planInsertion(lines, { startLine: 1, endLine: 1, empty: true, endsAtLineStart: false }, slash, "a1");
  assert.deepEqual(plan, [{ beforeLine: 1, text: "\t// <dc a1/>" }]);
});

test("span wraps the selected lines", () => {
  const lines = ["a", "  b", "  c", "d"];
  const plan = planInsertion(lines, { startLine: 1, endLine: 2, empty: false, endsAtLineStart: false }, slash, "s");
  assert.equal(applyInsertions(lines.join("\n"), plan), "a\n  // <dc s>\n  b\n  c\n  // </dc s>\nd");
});

test("a selection ending at column 0 does not include that line", () => {
  const lines = ["a", "b", "c"];
  const plan = planInsertion(lines, { startLine: 0, endLine: 2, empty: false, endsAtLineStart: true }, slash, "s");
  assert.equal(applyInsertions(lines.join("\n"), plan), "// <dc s>\na\nb\n// </dc s>\nc");
});

test("CRLF text keeps CRLF", () => {
  const plan = [{ beforeLine: 1, text: "# x" }];
  assert.equal(applyInsertions("a\r\nb", plan), "a\r\n# x\r\nb");
});

test("block-comment languages wrap the tag", () => {
  assert.equal(commentLine(delimitersFor("html")!, "<dc x/>"), "<!-- <dc x/> -->");
  assert.equal(delimitersFor("brainfuck"), undefined);
});

// Acceptance criterion 3: what we insert must pass `dc lint`. Uses the real binary when built.
const bin = fileURLToPath(new URL(`../../cli/target/debug/dc${process.platform === "win32" ? ".exe" : ""}`, import.meta.url));
const dir = fileURLToPath(new URL("../../cli/tests/fixtures/spec", import.meta.url));
const cases: [string, string, string][] = [
  ["go", "x.go", "package x\n\nfunc f() {\n\tprintln()\n}\n"],
  ["python", "x.py", "def f():\n    pass\n"],
  ["rust", "x.rs", "fn f() {\n    1;\n}\n"],
  ["typescript", "x.ts", "function f() {\n  return 1;\n}\n"],
  ["markdown", "x.md", "# T\n\ntext\n"],
];
for (const [lang, file, text] of cases) {
  test(`real dc accepts inserted anchors (${lang})`, { skip: !existsSync(bin) }, async () => {
    const d = delimitersFor(lang)!;
    for (const sel of [
      { startLine: 1, endLine: 1, empty: true, endsAtLineStart: false },
      { startLine: 1, endLine: 2, empty: false, endsAtLineStart: false },
    ]) {
      const out = applyInsertions(text, planInsertion(text.split("\n"), sel, d, "n1"));
      const r = await lintBuffer({ path: bin, gitRoot: false }, dir, file, out);
      assert.equal(r.summary.errors, 0, `${lang}: ${JSON.stringify(r.diagnostics)}\n${out}`);
    }
  });
}
