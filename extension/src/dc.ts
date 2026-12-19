// Subprocess wrapper around the `dc` CLI. Free of any `vscode` import so it can be tested with recorded output.
import { spawn } from "node:child_process";

export const SUPPORTED_SCHEMA_VERSION = 1;

export interface RunOptions {
  cwd: string;
  stdin?: string;
  timeoutMs: number;
}

export interface RunResult {
  code: number | null;
  stdout: string;
  stderr: string;
}

/** Runs a command. Rejects with a DcError when it cannot be started or times out. */
export type Runner = (cmd: string, args: string[], opts: RunOptions) => Promise<RunResult>;

export type DcErrorKind = "not-found" | "timeout" | "failed" | "bad-output" | "version";

export class DcError extends Error {
  readonly kind: DcErrorKind;
  constructor(kind: DcErrorKind, message: string) {
    super(message);
    this.kind = kind;
  }
}

export interface Comment {
  id: string;
  kind: "span" | "point";
  startLine: number;
  endLine: number;
  summary: string | null;
  comment: string | null;
  source: string | null;
}

export interface ShowResult {
  schemaVersion: number;
  file: string;
  line: number;
  comments: Comment[];
  warnings: string[];
}

export interface Diagnostic {
  file: string;
  line: number;
  column: number;
  severity: "error" | "warning";
  code: string;
  message: string;
}

export interface LintResult {
  schemaVersion: number;
  diagnostics: Diagnostic[];
  summary: { errors: number; warnings: number };
}

export interface Options {
  path: string;
  gitRoot: boolean;
  timeoutMs?: number;
  run?: Runner;
}

export const spawnRunner: Runner = (cmd, args, opts) =>
  new Promise((resolve, reject) => {
    const child = spawn(cmd, args, { cwd: opts.cwd, stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
    const out: Buffer[] = [];
    const err: Buffer[] = [];
    let settled = false;
    const finish = (f: () => void) => {
      if (!settled) {
        settled = true;
        clearTimeout(timer);
        f();
      }
    };
    const timer = setTimeout(() => {
      child.kill();
      finish(() => reject(new DcError("timeout", `dc did not finish within ${opts.timeoutMs} ms`)));
    }, opts.timeoutMs);
    child.stdout.on("data", (d: Buffer) => out.push(d));
    child.stderr.on("data", (d: Buffer) => err.push(d));
    child.on("error", (e: NodeJS.ErrnoException) =>
      finish(() =>
        reject(
          e.code === "ENOENT"
            ? new DcError("not-found", `cannot find \`${cmd}\`; set dc.path or put dc on PATH`)
            : new DcError("failed", `cannot run \`${cmd}\`: ${e.message}`),
        ),
      ),
    );
    child.on("close", (code) =>
      finish(() => resolve({ code, stdout: Buffer.concat(out).toString("utf8"), stderr: Buffer.concat(err).toString("utf8") })),
    );
    // A process that exits without reading stdin raises EPIPE here; the exit code tells the story.
    child.stdin.on("error", () => {});
    child.stdin.end(opts.stdin ?? "");
  });

function parseJson<T extends { schemaVersion: number }>(r: RunResult, what: string): T {
  let v: T;
  try {
    v = JSON.parse(r.stdout) as T;
  } catch {
    throw new DcError("bad-output", `${what}: dc printed output that is not JSON`);
  }
  if (typeof v.schemaVersion !== "number") {
    throw new DcError("bad-output", `${what}: dc output has no schemaVersion`);
  }
  if (v.schemaVersion > SUPPORTED_SCHEMA_VERSION) {
    throw new DcError(
      "version",
      `${what}: dc uses format ${v.schemaVersion}, newer than this extension understands (${SUPPORTED_SCHEMA_VERSION}); update the extension`,
    );
  }
  return v;
}

function failure(r: RunResult, what: string): DcError {
  const text = r.stderr.trim().split("\n").find((l) => l.trim()) ?? `exit code ${r.code}`;
  return new DcError("failed", `${what}: ${text}`);
}

/** `dc show <file>:<line> --stdin`, with the buffer text on stdin. Exit code 0 is the only success. */
export async function show(o: Options, cwd: string, file: string, line: number, text: string): Promise<ShowResult> {
  const args = ["show", `${file}:${line}`, "--stdin", ...(o.gitRoot ? ["--git-root"] : [])];
  const r = await (o.run ?? spawnRunner)(o.path, args, { cwd, stdin: text, timeoutMs: o.timeoutMs ?? 5000 });
  if (r.code !== 0) throw failure(r, "dc show");
  return parseJson<ShowResult>(r, "dc show");
}

/** `dc lint --format json --stdin-filename <file>`. Exit code 1 means findings with errors, which is not a failure. */
export async function lintBuffer(o: Options, cwd: string, file: string, text: string): Promise<LintResult> {
  const args = ["lint", "--format", "json", "--stdin-filename", file, ...(o.gitRoot ? ["--git-root"] : [])];
  const r = await (o.run ?? spawnRunner)(o.path, args, { cwd, stdin: text, timeoutMs: o.timeoutMs ?? 5000 });
  if (r.code !== 0 && r.code !== 1) throw failure(r, "dc lint");
  return parseJson<LintResult>(r, "dc lint");
}

/** `dc lint --format json <path>` on a file as it is on disk, for sidecars. */
export async function lintDisk(o: Options, cwd: string, file: string): Promise<LintResult> {
  const args = ["lint", "--format", "json", ...(o.gitRoot ? ["--git-root"] : []), file];
  const r = await (o.run ?? spawnRunner)(o.path, args, { cwd, timeoutMs: o.timeoutMs ?? 5000 });
  if (r.code !== 0 && r.code !== 1) throw failure(r, "dc lint");
  return parseJson<LintResult>(r, "dc lint");
}

/** True for `.dc.yaml` and `.<name>.dc.yaml` file names. */
export function isSidecarName(name: string): boolean {
  return /^\.(.+\.)?dc\.yaml$/.test(name);
}

/** Converts a 1-based column counted in Unicode scalar values (as `dc` reports) to a 0-based UTF-16 offset. */
export function columnToUtf16(lineText: string, column: number): number {
  let units = 0;
  let chars = 0;
  for (const ch of lineText) {
    if (chars >= column - 1) break;
    units += ch.length;
    chars++;
  }
  return units;
}
