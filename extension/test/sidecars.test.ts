import assert from "node:assert/strict";
import * as path from "node:path";
import { test } from "node:test";
import { addEntry, chooseSidecar, findKeyLine, relPathFor, removeEntry, scanSidecarKeys, sidecarOutline, sourceOfFileSidecar } from "../src/sidecars.ts";

const p = (...s: string[]) => path.resolve("/proj", ...s);
const has = (...files: string[]) => ({ exists: (f: string) => files.map((x) => path.resolve(x)).includes(path.resolve(f)) });

test("the file's own sidecar wins, then the directory's, then parents nearest first", () => {
  const file = p("src", "a", "main.go");
  assert.deepEqual(chooseSidecar(file, has(p("src/a/.main.go.dc.yaml"), p("src/a/.dc.yaml")), false), {
    path: p("src/a/.main.go.dc.yaml"), kind: "file", isNew: false,
  });
  assert.deepEqual(chooseSidecar(file, has(p("src/a/.dc.yaml"), p("src/.dc.yaml")), false), { path: p("src/a/.dc.yaml"), kind: "dir", isNew: false });
  assert.deepEqual(chooseSidecar(file, has(p(".dc.yaml"), p("src/.dc.yaml")), false), { path: p("src/.dc.yaml"), kind: "dir", isNew: false });
});

test("without any sidecar the file's own is created; a .git directory ends the search when asked", () => {
  const file = p("src", "main.go");
  const fresh = { path: p("src/.main.go.dc.yaml"), kind: "file", isNew: true };
  assert.deepEqual(chooseSidecar(file, has(), false), fresh);
  assert.deepEqual(chooseSidecar(file, has(p("src/.git"), p(".dc.yaml")), true), fresh);
  assert.equal(chooseSidecar(file, has(p("src/.git"), p(".dc.yaml")), false).path, p(".dc.yaml"));
});

test("relPathFor uses forward slashes", () => {
  assert.equal(relPathFor(p("src/.dc.yaml"), p("src/a/b.go")), "a/b.go");
});

test("a file sidecar gets a quoted key and an empty block at the end", () => {
  const r = addEntry('"0": first\n', "file", "7", "x.go");
  assert.equal(r.text, '"0": first\n"7": |\n  \n');
  assert.deepEqual([r.line, r.column, r.existed], [2, 2, false]);
  assert.equal(addEntry("", "file", "a-b", "x.go").text, '"a-b": |\n  \n');
});

test("an id that already has an entry is left alone", () => {
  const r = addEntry('"0": first\n"7": |\n  hi\n', "file", "7", "x.go");
  assert.deepEqual([r.existed, r.line], [true, 1]);
});

test("a dir sidecar gets the entry under the file's key, or a new key", () => {
  const text = '"a.go":\n  "1": one\n\n"b.go":\n  "2": two\n';
  const under = addEntry(text, "dir", "9", "a.go");
  assert.equal(under.text, '"a.go":\n  "1": one\n  "9": |\n    \n\n"b.go":\n  "2": two\n');
  assert.deepEqual([under.line, under.column], [3, 4]);
  const fresh = addEntry(text, "dir", "9", "c.go");
  assert.equal(fresh.text, text + '"c.go":\n  "9": |\n    \n');
});

test("a dir sidecar with a metadata document keeps it, and keys are looked up in the comments document only", () => {
  const text = "root: true\n---\n";
  assert.equal(addEntry(text, "dir", "1", "a.go").text, 'root: true\n---\n"a.go":\n  "1": |\n    \n');
  assert.equal(addEntry("a.go: 1\n---\n", "dir", "1", "a.go").text, 'a.go: 1\n---\n"a.go":\n  "1": |\n    \n');
});

test("entries keep the file's line endings", () => {
  assert.equal(addEntry('"0": x\r\n', "file", "1", "a").text, '"0": x\r\n"1": |\r\n  \r\n');
});

test("removing an entry takes its whole block and nothing else", () => {
  const text = '"0": |\n  one\n\n  more\n\n"1": two\n"2": |\n  three\n';
  assert.equal(removeEntry(text, "file", "0", "x").text, '\n"1": two\n"2": |\n  three\n');
  assert.equal(removeEntry(text, "file", "2", "x").text, '"0": |\n  one\n\n  more\n\n"1": two\n');
  assert.equal(removeEntry(text, "file", "9", "x").removed, false);
});

test("removing the last entry of a file in a dir sidecar removes the file key too", () => {
  const text = 'root: true\n---\n"a.go":\n  "1": one\n"b.go":\n  "1": uno\n  "2": dos\n';
  assert.equal(removeEntry(text, "dir", "1", "a.go").text, 'root: true\n---\n"b.go":\n  "1": uno\n  "2": dos\n');
  assert.equal(removeEntry(text, "dir", "1", "b.go").text, 'root: true\n---\n"a.go":\n  "1": one\n"b.go":\n  "2": dos\n');
});

test("keys may be quoted either way or bare", () => {
  const lines = ["alpha: a", "'beta': b", '"0": c'];
  assert.deepEqual(["alpha", "beta", "0", "nope"].map((id) => findKeyLine(lines, id)), [0, 1, 2, 0]);
  assert.equal(findKeyLine(['"a.go":', "  x: 1", '"b.go":', "  x: 2"], "x", "b.go"), 3);
});

test("a body line that looks like a key is not an entry", () => {
  const file = '"0": |\n  7: first step\n"7": real\n';
  assert.equal(findKeyLine(file.split("\n"), "7"), 2);
  assert.equal(removeEntry(file, "file", "7", "x").text, '"0": |\n  7: first step\n');
  assert.equal(addEntry('"0": |\n  7: step\n', "file", "7", "x").existed, false);
  const dir = '"a.go":\n  "0": |\n    7: step\n  "7": real\n';
  assert.equal(removeEntry(dir, "dir", "7", "a.go").text, '"a.go":\n  "0": |\n    7: step\n');
});

test("scanSidecarKeys finds file keys and ids, never body lines or metadata", () => {
  const text = 'root: true\n---\n"src/a.rs":\n  "id-1": |\n    7: not a key\n  \'id-2\': short\n  bare: x\n"b.rs":\n  "1": y\n';
  const keys = scanSidecarKeys(text.split("\n"), "dir").map((k) => [k.role, k.text, k.file, k.line, k.start, k.end]);
  assert.deepEqual(keys, [
    ["file", "src/a.rs", undefined, 2, 1, 9],
    ["id", "id-1", "src/a.rs", 3, 3, 7],
    ["id", "id-2", "src/a.rs", 5, 3, 7],
    ["id", "bare", "src/a.rs", 6, 2, 6],
    ["file", "b.rs", undefined, 7, 1, 5],
    ["id", "1", "b.rs", 8, 3, 4],
  ]);
});

test("in a per-file sidecar every top-level key is an id, and the source is named by the sidecar", () => {
  const keys = scanSidecarKeys(['"a": |', "  body: x", '"b": y'], "file");
  assert.deepEqual(keys.map((k) => [k.role, k.text]), [["id", "a"], ["id", "b"]]);
  assert.equal(sourceOfFileSidecar(path.resolve("/p/.main.go.dc.yaml")), path.resolve("/p/main.go"));
  assert.equal(sourceOfFileSidecar(path.resolve("/p/.dc.yaml")), undefined);
});

test("sidecarOutline nests ids under their files and summarizes each comment", () => {
  const text = 'root: true\n---\n"a.rs":\n  "id-1": |\n    First line.\n\n    More.\n  "id-2": Short one\n"b.rs":\n  "1": |\n    Only\n';
  const o = sidecarOutline(text.split("\n"), "dir");
  assert.deepEqual(o.map((n) => [n.name, n.line, n.endLine, n.children.map((c) => [c.name, c.detail, c.line, c.endLine])]), [
    ["a.rs", 2, 7, [["id-1", "First line.", 3, 6], ["id-2", "Short one", 7, 7]]],
    ["b.rs", 8, 10, [["1", "Only", 9, 10]]],
  ]);
  const flat = sidecarOutline(['"x": |', "  Hello", '"y": there'], "file");
  assert.deepEqual(flat.map((n) => [n.name, n.detail, n.children.length]), [["x", "Hello", 0], ["y", "there", 0]]);
  assert.equal(sidecarOutline(['"x": |', `  ${"a".repeat(100)}`], "file")[0].detail.length, 80);
});
