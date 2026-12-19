import assert from "node:assert/strict";
import { readFileSync, existsSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { columnToUtf16, DcError, isSidecarName, lintBuffer, show, spawnRunner, type Runner } from "../src/dc.ts";

const rec = (n: string) => readFileSync(new URL(`./recorded/${n}`, import.meta.url), "utf8");
const fake = (code: number | null, stdout: string, stderr = ""): Runner => async () => ({ code, stdout, stderr });
const opts = (run: Runner) => ({ path: "dc", gitRoot: false, run });

test("show parses recorded dc output and passes the buffer on stdin", async () => {
  let seen: { args: string[]; stdin?: string } | undefined;
  const run: Runner = async (_c, args, o) => {
    seen = { args, stdin: o.stdin };
    return { code: 0, stdout: rec("show-main-go-13.json"), stderr: "" };
  };
  const r = await show(opts(run), "/w", "/w/src/main.go", 13, "buffer text");
  assert.deepEqual(seen?.args, ["show", "/w/src/main.go:13", "--stdin"]);
  assert.equal(seen?.stdin, "buffer text");
  assert.deepEqual(r.comments.map((c) => c.id), ["1", "0"]);
  assert.equal(r.comments[1].startLine, 10);
});

test("gitRoot adds --git-root", async () => {
  let args: string[] = [];
  const run: Runner = async (_c, a) => ((args = a), { code: 0, stdout: rec("show-main-go-13.json"), stderr: "" });
  await show({ path: "dc", gitRoot: true, run }, "/w", "f.go", 1, "");
  assert.ok(args.includes("--git-root"));
});

test("lint exit code 1 is findings, not a failure", async () => {
  const r = await lintBuffer(opts(fake(1, rec("lint-unclosed.json"))), "/w", "src/main.go", "x");
  assert.equal(r.summary.errors, 1);
  assert.equal(r.diagnostics[0].code, "unclosed-span");
});

test("exit code 2 becomes an error carrying dc's first stderr line", async () => {
  await assert.rejects(
    show(opts(fake(2, "", "dc: x.zzz: unsupported file type\n\nUsage: ...")), "/w", "x.zzz", 1, ""),
    (e: DcError) => e.kind === "failed" && e.message.includes("unsupported file type"),
  );
});

test("output that is not JSON is bad-output", async () => {
  await assert.rejects(show(opts(fake(0, "not json")), "/w", "f", 1, ""), (e: DcError) => e.kind === "bad-output");
});

test("a newer schemaVersion is refused", async () => {
  const newer = JSON.stringify({ schemaVersion: 2, file: "f", line: 1, comments: [], warnings: [] });
  await assert.rejects(show(opts(fake(0, newer)), "/w", "f", 1, ""), (e: DcError) => e.kind === "version");
});

test("a missing executable is reported as not-found", async () => {
  await assert.rejects(
    spawnRunner("dc-does-not-exist-xyz", [], { cwd: ".", timeoutMs: 2000 }),
    (e: DcError) => e.kind === "not-found",
  );
});

test("a run that exceeds the timeout is killed", async () => {
  await assert.rejects(
    spawnRunner(process.execPath, ["-e", "setTimeout(()=>{}, 10000)"], { cwd: ".", timeoutMs: 100 }),
    (e: DcError) => e.kind === "timeout",
  );
});

test("sidecar names", () => {
  assert.ok(isSidecarName(".dc.yaml"));
  assert.ok(isSidecarName(".main.go.dc.yaml"));
  assert.ok(!isSidecarName("main.go"));
  assert.ok(!isSidecarName("dc.yaml"));
});

test("columns count scalar values; the editor counts UTF-16 units", () => {
  assert.equal(columnToUtf16("abc", 1), 0);
  assert.equal(columnToUtf16("abc", 3), 2);
  assert.equal(columnToUtf16("a\u{1F600}b", 3), 3); // the emoji is one column but two units
  assert.equal(columnToUtf16("ab", 10), 2);
});

// Against the real binary, when one has been built (mise run build). Skipped otherwise.
const bin = fileURLToPath(new URL(`../../cli/target/debug/dc${process.platform === "win32" ? ".exe" : ""}`, import.meta.url));
const fixture = fileURLToPath(new URL("../../cli/tests/fixtures/spec", import.meta.url));
test("real dc: unsaved text is linted and shown", { skip: !existsSync(bin) }, async () => {
  const o = { path: bin, gitRoot: false };
  const lint = await lintBuffer(o, fixture, "src/main.go", "package main\n// <dc 0>\nfunc main() {}\n");
  assert.equal(lint.diagnostics[0].code, "unclosed-span");
  const r = await show(o, fixture, "src/main.go", 12, readFileSync(`${fixture}/src/main.go`, "utf8"));
  assert.deepEqual(r.comments.map((c) => c.id), ["0"]);
});
