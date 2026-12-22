import assert from "node:assert/strict";
import { readFileSync, existsSync } from "node:fs";
import * as path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import {
  columnToUtf16,
  DcError,
  isSidecarName,
  languageOptions,
  lintBuffer,
  lintDisk,
  MissingDelegateError,
  show,
  spawnRunner,
  type Runner,
} from "../src/dc.ts";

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

// Against the real binary, when one has been built (mise run build), and the Go delegate it needs. Skipped otherwise.
const exe = process.platform === "win32" ? ".exe" : "";
const bin = fileURLToPath(new URL(`../../cli/target/debug/dc${exe}`, import.meta.url));
const fixture = fileURLToPath(new URL("../../cli/tests/fixtures/spec", import.meta.url));
/** The directories dc searches for delegates (its --delegate-dir aside), as it searches them. */
const delegateDirs = [
  ...(process.env.DC_DELEGATE_DIR ?? "").split(path.delimiter).filter((d) => d !== ""),
  ...(process.env.PATH ?? "").split(path.delimiter).filter((d) => path.isAbsolute(d)),
];
const hasGoDelegate = delegateDirs.some((d) => existsSync(path.join(d, `dc-go${exe}`)));
const realSkip = !existsSync(bin)
  ? `no dc at ${bin}: run mise run build`
  : !hasGoDelegate
    ? "no dc-go on DC_DELEGATE_DIR or PATH: run mise run build and put cli/target/debug on one of them"
    : false;
test("real dc: unsaved text is linted and shown", { skip: realSkip }, async () => {
  const o = { path: bin, gitRoot: false };
  const lint = await lintBuffer(o, fixture, "src/main.go", "package main\n// <dc 0>\nfunc main() {}\n");
  assert.equal(lint.diagnostics[0].code, "unclosed-span");
  const r = await show(o, fixture, "src/main.go", 12, readFileSync(`${fixture}/src/main.go`, "utf8"));
  assert.deepEqual(r.comments.map((c) => c.id), ["0"]);
});

// Language delegates: a missing one is a structured condition, never "no comments".
test("show_parses_missing_delegate_json_into_the_error", async () => {
  await assert.rejects(show(opts(fake(2, rec("show-missing-delegate.json"), "dc: ...")), "/w", "main.rs", 1, ""), (e: unknown) => {
    assert.ok(e instanceof MissingDelegateError);
    assert.ok(e instanceof DcError);
    assert.deepEqual(e.info, {
      name: "dc-rust",
      language: "rust",
      version: "0.3.0",
      asset: "dc-rust-x86_64-pc-windows-msvc.exe",
      url: "https://github.com/mhvelplund/directors-comment/releases/download/v0.3.0/dc-rust-x86_64-pc-windows-msvc.exe",
    });
    assert.match(e.message, /rust files need the dc-rust delegate/);
    return true;
  });
});

test("show_delegate_failed_is_a_dc_error", async () => {
  await assert.rejects(show(opts(fake(2, rec("show-delegate-failed.json"), "dc: x")), "/w", "main.rs", 1, ""), (e: unknown) => {
    assert.ok(e instanceof DcError);
    assert.ok(!(e instanceof MissingDelegateError));
    assert.equal(e.kind, "failed");
    assert.match(e.message, /delegate failed: dc-rust: bad reply/);
    return true;
  });
});

test("lintBuffer_collects_the_delegate_from_a_diagnostic", async () => {
  const r = await lintBuffer(opts(fake(2, rec("lint-missing-delegate.json"))), "/w", "main.rs", "fn main() {}\n");
  assert.equal(r.diagnostics.length, 1);
  assert.equal(r.diagnostics[0].code, "missing-delegate");
  assert.deepEqual(r.missingDelegates.map((d) => d.name), ["dc-rust"]);
  assert.equal(r.missingDelegates[0].asset, "dc-rust-x86_64-pc-windows-msvc.exe");
  // Exit 1 findings carry no delegate.
  const plain = await lintBuffer(opts(fake(1, rec("lint-unclosed.json"))), "/w", "src/main.go", "x");
  assert.deepEqual(plain.missingDelegates, []);
});

test("lint_exit_2_keeps_delegate_failed_as_an_ordinary_diagnostic", async () => {
  const doc = {
    schemaVersion: 1,
    diagnostics: [{ file: "main.rs", line: 1, column: 1, severity: "error", code: "delegate-failed", message: "boom" }],
    summary: { errors: 1, warnings: 0 },
  };
  const r = await lintDisk(opts(fake(2, JSON.stringify(doc))), "/w", "main.rs");
  assert.equal(r.diagnostics[0].code, "delegate-failed");
  assert.deepEqual(r.missingDelegates, []);
});

test("args_include_language_id_or_lang", async () => {
  const seen: string[][] = [];
  const run: Runner = async (_c, a) => {
    seen.push(a);
    return { code: 0, stdout: a[0] === "show" ? rec("show-main-go-13.json") : rec("lint-unclosed.json"), stderr: "" };
  };
  await show({ ...opts(run), languageId: "rust" }, "/w", "f.rs", 1, "");
  await lintBuffer({ ...opts(run), languageId: "rust" }, "/w", "f.rs", "");
  await show({ ...opts(run), languageId: "c", lang: "cpp" }, "/w", "f.h", 1, "");
  await lintBuffer({ ...opts(run), languageId: "c", lang: "cpp" }, "/w", "f.h", "");
  await lintDisk({ ...opts(run), languageId: "c", lang: "cpp" }, "/w", ".f.h.dc.yaml");
  const flags = (a: string[]) => a.filter((x, i) => x.startsWith("--l") || a[i - 1]?.startsWith("--l"));
  assert.deepEqual(flags(seen[0]), ["--language-id", "rust"]);
  assert.deepEqual(flags(seen[1]), ["--language-id", "rust"]);
  assert.deepEqual(flags(seen[2]), ["--lang", "cpp"]); // --lang wins
  assert.deepEqual(flags(seen[3]), ["--lang", "cpp"]);
  assert.deepEqual(flags(seen[4]), []); // dc refuses the flags with paths
});

test("exit_2_without_json_is_still_a_failure", async () => {
  const stderr = "dc: .dc-languages.yaml: bad-languages: expected a mapping\n";
  for (const call of [
    () => show(opts(fake(2, "", stderr)), "/w", "f.rs", 1, ""),
    () => lintBuffer(opts(fake(2, "", stderr)), "/w", "f.rs", ""),
    () => lintDisk(opts(fake(2, "not json", stderr)), "/w", "f.rs"),
  ]) {
    await assert.rejects(call(), (e: DcError) => e.kind === "failed" && e.message.includes("bad-languages"));
  }
});

test("exit_2_without_a_delegate_object_is_still_a_failure", async () => {
  const noInfo = JSON.stringify({ schemaVersion: 1, error: { code: "missing-delegate", message: "m" } });
  const badInfo = JSON.stringify({ schemaVersion: 1, error: { code: "missing-delegate", message: "m", delegate: { name: 1 } } });
  for (const out of [noInfo, badInfo]) {
    await assert.rejects(show(opts(fake(2, out, "dc: no delegate\n")), "/w", "f.rs", 1, ""), (e: unknown) => {
      assert.ok(e instanceof DcError && !(e instanceof MissingDelegateError));
      assert.equal(e.kind, "failed");
      return true;
    });
  }
});

test("env_is_passed_to_the_runner", async () => {
  let env: Record<string, string> | undefined;
  let timeout = 0;
  const run: Runner = async (_c, _a, o) => ((env = o.env), (timeout = o.timeoutMs), { code: 0, stdout: rec("show-main-go-13.json"), stderr: "" });
  await show({ ...opts(run), env: { DC_DELEGATE_DIR: "/store" } }, "/w", "f.rs", 1, "");
  assert.deepEqual(env, { DC_DELEGATE_DIR: "/store" });
  assert.equal(timeout, 15000); // a call may start a delegate, which is slower than dc alone
});

test("lintBuffer and lintDisk also allow 15000 ms by default", async () => {
  const timeouts: number[] = [];
  const lint = JSON.stringify({ schemaVersion: 1, diagnostics: [], summary: { errors: 0, warnings: 0 } });
  const run: Runner = async (_c, _a, o) => (timeouts.push(o.timeoutMs), { code: 0, stdout: lint, stderr: "" });
  await lintBuffer(opts(run), "/w", "f.rs", "");
  await lintDisk(opts(run), "/w", ".f.rs.dc.yaml");
  assert.deepEqual(timeouts, [15000, 15000]);
});

test("spawnRunner merges env over the process environment", async () => {
  const r = await spawnRunner(process.execPath, ["-e", "process.stdout.write(process.env.DC_TEST_X + ' ' + typeof process.env.PATH)"], {
    cwd: ".",
    timeoutMs: 5000,
    env: { DC_TEST_X: "set" },
  });
  assert.equal(r.stdout, "set string");
});

test("languageOptions: .h follows the header setting, other files pass a useful editor id", () => {
  assert.deepEqual(languageOptions("/w/a.h", "c", "cpp"), { lang: "cpp" });
  assert.deepEqual(languageOptions("/w/A.H", "cpp", "c"), { lang: "c" });
  assert.deepEqual(languageOptions("/w/run", "shellscript", "cpp"), { languageId: "shellscript" });
  assert.deepEqual(languageOptions("/w/a.rs", "plaintext", "cpp"), {});
  assert.deepEqual(languageOptions("/w/a.rs", undefined, "cpp"), {});
});

// A delegate on PATH that cannot start: dc says `delegate-failed` but names what to install.
const RUST_ASSET = {
  name: "dc-rust",
  language: "rust",
  version: "0.3.0",
  asset: "dc-rust-x86_64-pc-windows-msvc.exe",
  url: "https://github.com/mhvelplund/directors-comment/releases/download/v0.3.0/dc-rust-x86_64-pc-windows-msvc.exe",
};

test("show_delegate_failed_with_a_delegate_offers_it_as_broken", async () => {
  const out = JSON.stringify({ schemaVersion: 1, error: { code: "delegate-failed", message: "boom", delegate: RUST_ASSET } });
  await assert.rejects(show(opts(fake(2, out, "dc: boom")), "/w", "main.rs", 1, ""), (e: unknown) => {
    assert.ok(e instanceof MissingDelegateError);
    assert.deepEqual(e.info, { ...RUST_ASSET, broken: true, reason: "boom" });
    return true;
  });
});

test("lint_delegate_failed_with_a_delegate_is_offered_as_broken", async () => {
  const doc = {
    schemaVersion: 1,
    diagnostics: [{ file: "main.rs", line: 1, column: 1, severity: "error", code: "delegate-failed", message: "boom", delegate: RUST_ASSET }],
    summary: { errors: 1, warnings: 0 },
  };
  const r = await lintDisk(opts(fake(2, JSON.stringify(doc))), "/w", "main.rs");
  const broken = { ...RUST_ASSET, broken: true, reason: "boom" };
  assert.deepEqual(r.missingDelegates, [broken]);
  assert.deepEqual(r.diagnostics[0].delegate, broken);
});

test("only_the_error_code_decides_whether_a_delegate_is_broken", async () => {
  const claimed = { ...RUST_ASSET, broken: true, reason: "x" };
  const out = JSON.stringify({ schemaVersion: 1, error: { code: "missing-delegate", message: "m", delegate: claimed } });
  await assert.rejects(show(opts(fake(2, out, "dc: m")), "/w", "main.rs", 1, ""), (e: unknown) => {
    assert.ok(e instanceof MissingDelegateError);
    assert.deepEqual(e.info, RUST_ASSET);
    return true;
  });
});
