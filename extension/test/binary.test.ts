import assert from "node:assert/strict";
import * as path from "node:path";
import { test } from "node:test";
import { bundledName, resolveDcPath } from "../src/binary.ts";

const ext = path.join("x", "ext");
const bundled = path.join(ext, "bin", "dc");

test("an explicit dc.path wins over the bundled binary", () => {
  assert.equal(resolveDcPath("/opt/dc", ext, () => true, "linux"), "/opt/dc");
});

test("the default setting uses the bundled binary when it exists", () => {
  assert.equal(resolveDcPath("dc", ext, (p) => p === bundled, "linux"), bundled);
  assert.equal(resolveDcPath(undefined, ext, (p) => p === bundled, "linux"), bundled);
});

test("without a bundled binary it falls back to PATH", () => {
  assert.equal(resolveDcPath("dc", ext, () => false, "linux"), "dc");
  assert.equal(resolveDcPath("  ", ext, () => false, "linux"), "dc");
});

test("the bundled binary is dc.exe on Windows", () => {
  assert.equal(bundledName("win32"), "dc.exe");
  assert.equal(bundledName("darwin"), "dc");
  assert.equal(resolveDcPath("dc", ext, (p) => p.endsWith("dc.exe"), "win32"), path.join(ext, "bin", "dc.exe"));
});
