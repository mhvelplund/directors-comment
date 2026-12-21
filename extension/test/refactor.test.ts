import assert from "node:assert/strict";
import * as path from "node:path";
import { test } from "node:test";
import { renameAnchors } from "../src/anchors.ts";
import { entryAt, isRootText, moveTarget, sidecarChain } from "../src/refactor.ts";
import { addEntry, putEntry, removeEntry, renameEntry, sortSidecar, takeEntry } from "../src/sidecars.ts";

const p = (...s: string[]) => path.resolve("/proj", ...s);
const io = (existing: string[] = [], roots: string[] = []) => ({
  exists: (f: string) => [...existing, ...roots].map((x) => path.resolve(x)).includes(path.resolve(f)),
  isRoot: (f: string) => roots.map((x) => path.resolve(x)).includes(path.resolve(f)),
});

test("the chain runs from the file's sidecar up to the workspace folder", () => {
  const chain = sidecarChain(p("src/main.go"), io(), false, p("."));
  assert.deepEqual(chain.map((l) => l.path), [p("src/.main.go.dc.yaml"), p("src/.dc.yaml"), p(".dc.yaml")]);
  assert.deepEqual(chain.map((l) => l.kind), ["file", "dir", "dir"]);
});

test("a root sidecar or a git root ends the chain", () => {
  assert.equal(sidecarChain(p("a/b/f.go"), io([], [p("a/.dc.yaml")]), false, p(".")).at(-1)!.path, p("a/.dc.yaml"));
  assert.equal(sidecarChain(p("a/b/f.go"), io([p("a/.git")]), true, p(".")).at(-1)!.path, p("a/.dc.yaml"));
  assert.equal(sidecarChain(p("a/b/f.go"), io([p("a/.git")]), false, p(".")).at(-1)!.path, p(".dc.yaml"));
});

test("moving up goes towards the root, down towards the file, and both stop at the ends", () => {
  const chain = sidecarChain(p("src/main.go"), io(), false, p("."));
  assert.equal(moveTarget(chain, p("src/.dc.yaml"), "up")?.path, p(".dc.yaml"));
  assert.equal(moveTarget(chain, p("src/.dc.yaml"), "down")?.path, p("src/.main.go.dc.yaml"));
  assert.equal(moveTarget(chain, p(".dc.yaml"), "up"), undefined);
  assert.equal(moveTarget(chain, p("src/.main.go.dc.yaml"), "down"), undefined);
  assert.equal(moveTarget(chain, p("elsewhere/.dc.yaml"), "up"), undefined);
});

test("root marker detection needs a metadata document", () => {
  assert.equal(isRootText("root: true\n---\n"), true);
  assert.equal(isRootText("root: false\n---\n"), false);
  assert.equal(isRootText("root: true\n"), false);
});

test("the entry under the cursor, with its file key", () => {
  const lines = '"a.go":\n  "1": one\n  "2": |\n    two\n"b.go":\n  "3": x\n'.split("\n");
  assert.deepEqual(entryAt(lines, "dir", 3), { id: "2", file: "a.go" });
  assert.equal(entryAt(lines, "dir", 0), undefined);
  assert.deepEqual(entryAt(['"1": a', '"2": b'], "file", 1), { id: "2", file: undefined });
});

test("sorting orders ids, keeps comments and metadata with their entries, and is idempotent", () => {
  const text = 'root: true\n---\n"b.go":\n  "z": 1\n\n  # about a\n  "A": |\n    text\n"a.go":\n  "m": 2\n';
  const sorted = sortSidecar(text, "dir");
  assert.equal(sorted, 'root: true\n---\n"a.go":\n  "m": 2\n"b.go":\n  # about a\n  "A": |\n    text\n  "z": 1\n');
  assert.equal(sortSidecar(sorted, "dir"), sorted);
  assert.equal(sortSidecar('"b": 1\r\n"a": 2\r\n', "file"), '"a": 2\r\n"b": 1\r\n');
});

test("add and remove leave the sidecar sorted", () => {
  const added = addEntry('"b": x\n"d": y\n', "file", "c", "f.go");
  assert.equal(added.text, '"b": x\n"c": |\n  \n"d": y\n');
  assert.equal(added.line, 2);
  assert.equal(removeEntry('"c": x\n"a": y\n"b": z\n', "file", "b", "f.go").text, '"a": y\n"c": x\n');
});

test("a comment moves between a per-file and a per-directory sidecar with its indent adjusted", () => {
  const took = takeEntry('"a": one\n"b": |\n  long\n  text\n', "file", "b", "main.go");
  assert.deepEqual(took.block, ['"b": |', "  long", "  text"]);
  assert.equal(took.text, '"a": one\n');
  const put = putEntry('"main.go":\n  "a": 1\n', "dir", "main.go", took.block);
  assert.equal(put.text, '"main.go":\n  "a": 1\n  "b": |\n    long\n    text\n');
  const fresh = putEntry("", "dir", "src/main.go", took.block);
  assert.equal(fresh.text, '"src/main.go":\n  "b": |\n    long\n    text\n');
  assert.equal(putEntry(put.text, "dir", "main.go", took.block).existed, true);
});

test("taking the last entry of a file drops its key; leading comments move along", () => {
  const took = takeEntry('"a.go":\n  # why\n  "1": x\n"b.go":\n  "2": y\n', "dir", "1", "a.go");
  assert.equal(took.text, '"b.go":\n  "2": y\n');
  assert.deepEqual(took.block, ["# why", '"1": x']);
});

test("renaming rewrites the key and sorts; anchors of every kind change, other ids do not", () => {
  assert.deepEqual(renameEntry('"a": x\n"b": y\n', "file", "a", "c", "f.go"), { text: '"b": y\n"c": x\n', renamed: true });
  assert.equal(renameEntry('"a": x\n', "file", "q", "c", "f.go").renamed, false);
  assert.deepEqual(renameAnchors(["// <dc a>", "x // </DC a>", "// <dc a/>", "// <dc ab>"], "a", "n"), ["// <dc n>", "x // </DC n>", "// <dc n/>", "// <dc ab>"]);
});
