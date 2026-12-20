// Create and delete as the commands do them (pure edits only), checked by the real `dc lint` when it is built.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { applyInsertions, applyRemovals, delimitersFor, planInsertion, planRemoval } from "../src/anchors.ts";
import { lintDisk } from "../src/dc.ts";
import { addEntry, chooseSidecar, relPathFor, removeEntry } from "../src/sidecars.ts";

const cli = fileURLToPath(new URL("../../cli/target/debug/", import.meta.url));
const bin = path.join(cli, `dc${process.platform === "win32" ? ".exe" : ""}`);
const opts = { path: bin, gitRoot: false, env: { DC_DELEGATE_DIR: cli } };

const SRC = "package main\n\nfunc main() {\n\tprintln(1)\n\tprintln(2)\n}\n";

async function lint(root: string): Promise<string[]> {
  return (await lintDisk(opts, root, ".")).diagnostics.map((d) => `${d.severity} ${d.code} ${d.message}`);
}

function create(root: string, rel: string, id: string, sel: { startLine: number; endLine: number; empty: boolean }): void {
  const file = path.join(root, rel);
  const src = readFileSync(file, "utf8");
  writeFileSync(file, applyInsertions(src, planInsertion(src.split("\n"), { ...sel, endsAtLineStart: false }, delimitersFor("go")!, id)));
  const choice = chooseSidecar(file, { exists: existsSync }, false);
  const current = choice.isNew ? "" : readFileSync(choice.path, "utf8");
  const add = addEntry(current, choice.kind, id, relPathFor(choice.path, file));
  writeFileSync(choice.path, add.text);
}

function remove(root: string, rel: string, id: string): void {
  const file = path.join(root, rel);
  const src = readFileSync(file, "utf8");
  writeFileSync(file, applyRemovals(src, planRemoval(src.split("\n"), id, delimitersFor("go")).edits));
  const choice = chooseSidecar(file, { exists: existsSync }, false);
  writeFileSync(choice.path, removeEntry(readFileSync(choice.path, "utf8"), choice.kind, id, relPathFor(choice.path, file)).text);
}

for (const layout of ["file", "dir"] as const) {
  test(`create then delete leaves ${layout} sidecars lint-clean`, { skip: !existsSync(bin) }, async () => {
    const root = mkdtempSync(path.join(tmpdir(), "dc-authoring-"));
    try {
      mkdirSync(path.join(root, "src"));
      writeFileSync(path.join(root, "src", "main.go"), SRC);
      if (layout === "dir") {
        writeFileSync(path.join(root, "src", "other.go"), "package main\n// <dc x/>\nvar v = 1\n");
        writeFileSync(path.join(root, "src", ".dc.yaml"), '"other.go":\n  "x": hi\n');
      }
      create(root, "src/main.go", "pt", { startLine: 3, endLine: 3, empty: true });
      create(root, "src/main.go", "0", { startLine: 2, endLine: 5, empty: false });
      const shown = await lint(root);
      // An empty stub is the user's to fill in; it must not be an error, and the anchors must resolve.
      assert.deepEqual(shown.filter((s) => s.startsWith("error")), [], shown.join("\n"));
      remove(root, "src/main.go", "pt");
      remove(root, "src/main.go", "0");
      assert.equal(readFileSync(path.join(root, "src", "main.go"), "utf8"), SRC);
      const after = await lint(root);
      assert.deepEqual(after, [], after.join("\n"));
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
}
