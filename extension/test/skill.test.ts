import assert from "node:assert/strict";
import * as path from "node:path";
import type { ExecFileException } from "node:child_process";
import { test } from "node:test";
import { installedPaths, installInvocation, installSkill, isInstalled, SKILLS_VERSION, type RawResult } from "../src/skill.ts";

const ok: RawResult = { code: 0, stdout: "installed", stderr: "" };

test("the install is non-interactive, global and pinned", () => {
  const inv = installInvocation("linux", { PATH: "/bin" });
  assert.equal(inv.command, "npx");
  assert.deepEqual(inv.args, [
    "--yes", `skills@${SKILLS_VERSION}`, "add", "mhvelplund/directors-comment", "--skill", "directors-comments", "--skill", "directors-commentary", "--global", "--yes",
  ]);
  assert.equal(inv.env.CI, "1");
  assert.equal(inv.env.DISABLE_TELEMETRY, "1");
  assert.equal(inv.env.PATH, "/bin");
  assert.ok(!inv.args.includes("--agent"), "agents are left to detection");
  assert.equal(inv.shell, false);
});

test("on Windows npx is the .cmd shim, run through a shell", () => {
  const inv = installInvocation("win32", {});
  assert.equal(inv.command, "npx.cmd");
  assert.equal(inv.shell, true);
});

test("the skills count as installed when each has either global location", () => {
  const [shared, claude] = installedPaths("directors-comments", "/home/u");
  assert.equal(shared, path.join("/home/u", ".agents", "skills", "directors-comments"));
  const [sharedCommentary, claudeCommentary] = installedPaths("directors-commentary", "/home/u");
  assert.equal(isInstalled("/home/u", (p) => [shared, sharedCommentary].includes(p)), true);
  assert.equal(isInstalled("/home/u", (p) => [claude, claudeCommentary].includes(p)), true);
  assert.equal(isInstalled("/home/u", () => false), false);
});

test("having only the reference skill is not enough, so the companion gets offered", () => {
  const [shared] = installedPaths("directors-comments", "/home/u");
  assert.equal(isInstalled("/home/u", (p) => p === shared), false);
});

test("a clean exit is success and keeps the output", async () => {
  assert.deepEqual(await installSkill(async () => ok), { ok: true, output: "installed" });
});

test("a missing npx is reported as such", async () => {
  const r = await installSkill(async () => ({ code: null, stdout: "", stderr: "", error: Object.assign(new Error("x"), { code: "ENOENT" }) as ExecFileException }));
  assert.equal(r.ok, false);
  assert.equal(!r.ok && r.reason, "npx-missing");
});

test("a Windows shell that cannot find npx is reported as a missing npx", async () => {
  const r = await installSkill(
    async () => ({ code: 1, stdout: "", stderr: "'npx.cmd' is not recognized as an internal or external command" }),
    installInvocation("win32", {}),
  );
  assert.equal(!r.ok && r.reason, "npx-missing");
});

test("a killed process is a timeout", async () => {
  const r = await installSkill(async () => ({ code: null, stdout: "", stderr: "", error: Object.assign(new Error("x"), { killed: true }) as ExecFileException }), undefined, 5000);
  assert.equal(!r.ok && r.reason, "timeout");
  assert.match(!r.ok ? r.message : "", /5 seconds/);
});

test("a non-zero exit fails and carries stderr", async () => {
  const r = await installSkill(async () => ({ code: 2, stdout: "", stderr: "boom" }));
  assert.equal(!r.ok && r.reason, "failed");
  assert.equal(!r.ok && r.output, "boom");
});
