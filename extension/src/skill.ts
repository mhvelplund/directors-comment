// Installs the agent skill with `npx skills`. Kept free of `vscode` imports so it can be tested directly.
//
// `skills add` is interactive (a TUI) unless told otherwise. `-y` skips its prompts and `-g` installs into the user's
// home. Without `--agent` it targets the agents it detects (its `-a` default is "last selected, else detected").
import { execFile, type ExecFileException } from "node:child_process";
import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";

/** Pinned so a change in the third-party CLI's flags cannot silently break the install. */
export const SKILLS_VERSION = "1.11.0";
export const SKILL_SOURCE = "mhvelplund/directors-comment";
/** The reference skill (mechanics) and its companion (working style: record and respect decisions). */
export const SKILL_NAMES = ["directors-comments", "directors-commentary"];
export const INSTALL_TIMEOUT_MS = 120_000;

export interface Invocation {
  command: string;
  args: string[];
  env: Record<string, string | undefined>;
  /** npx is a .cmd shim on Windows, which Node only runs through a shell. The arguments are constants. */
  shell: boolean;
}

/** The `npx skills add` command line, with everything that could make it wait for input switched off. */
export function installInvocation(
  platform: NodeJS.Platform = process.platform,
  env: Record<string, string | undefined> = process.env,
): Invocation {
  return {
    command: platform === "win32" ? "npx.cmd" : "npx",
    args: ["--yes", `skills@${SKILLS_VERSION}`, "add", SKILL_SOURCE, ...SKILL_NAMES.flatMap((n) => ["--skill", n]), "--global", "--yes"],
    env: { ...env, CI: "1", DISABLE_TELEMETRY: "1", DO_NOT_TRACK: "1" },
    shell: platform === "win32",
  };
}

/** Where a global install of one skill lands: the shared copy, and the Claude Code link into it. */
export function installedPaths(name: string, home: string = os.homedir()): string[] {
  return [path.join(home, ".agents", "skills", name), path.join(home, ".claude", "skills", name)];
}

/** Installed means every skill is present, so a machine that has only the first one is offered the companion. */
export function isInstalled(home?: string, exists: (p: string) => boolean = fs.existsSync): boolean {
  return SKILL_NAMES.every((name) => installedPaths(name, home).some(exists));
}

export interface RawResult {
  code: number | null;
  stdout: string;
  stderr: string;
  /** Set when the process could not start (ENOENT) or was killed (timeout). */
  error?: ExecFileException;
}

export type Runner = (inv: Invocation, timeoutMs: number) => Promise<RawResult>;

export type InstallResult =
  | { ok: true; output: string }
  | { ok: false; reason: "npx-missing" | "timeout" | "failed"; message: string; output: string };

/** Runs the invocation with stdin closed, so nothing can wait for a keypress. */
export const run: Runner = (inv, timeoutMs) =>
  new Promise((resolve) => {
    const child = execFile(
      inv.command,
      inv.args,
      { env: inv.env, shell: inv.shell, timeout: timeoutMs, windowsHide: true },
      (error, stdout, stderr) => {
        const code = error && typeof error.code === "number" ? error.code : error ? null : 0;
        resolve({ code, stdout, stderr, error: error ?? undefined });
      },
    );
    child.stdin?.end();
  });

export async function installSkill(
  runner: Runner = run,
  inv: Invocation = installInvocation(),
  timeoutMs: number = INSTALL_TIMEOUT_MS,
): Promise<InstallResult> {
  const r = await runner(inv, timeoutMs);
  const output = [r.stdout, r.stderr].filter((s) => s.trim()).join("\n");
  if (r.error?.code === "ENOENT" || (inv.shell && r.code === 127) || (inv.shell && r.code === 1 && /not recognized/i.test(r.stderr))) {
    return { ok: false, reason: "npx-missing", message: "npx was not found. Install Node.js, then try again.", output };
  }
  if (r.error?.killed) {
    return { ok: false, reason: "timeout", message: `The install did not finish within ${timeoutMs / 1000} seconds.`, output };
  }
  if (r.code !== 0) {
    return { ok: false, reason: "failed", message: `npx skills exited with ${r.code ?? "an error"}.`, output };
  }
  return { ok: true, output };
}
