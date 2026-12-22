// Subprocess wrapper around the `dc` CLI. Free of any `vscode` import so it can be tested with recorded output.
import { spawn } from "node:child_process";

export const SUPPORTED_SCHEMA_VERSION = 1;

export interface RunOptions {
  cwd: string;
  stdin?: string;
  timeoutMs: number;
  /** Merged over `process.env` for the child. */
  env?: Record<string, string>;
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

/**
 * What `dc` reports about a language delegate worth downloading: one it could not find (`missing-delegate`), or one on
 * PATH that could not start (`delegate-failed`). Untrusted: it is subprocess output.
 */
export interface DelegateInfo {
  name: string;
  language: string;
  version: string;
  asset: string;
  url: string;
  /** Set by the extension for a `delegate-failed`: the delegate is there but cannot start, and `reason` says why. */
  broken?: boolean;
  reason?: string;
}

/** `dc show` on a file whose language delegate is not installed, or cannot start and can be replaced. */
export class MissingDelegateError extends DcError {
  readonly info: DelegateInfo;
  constructor(info: DelegateInfo, message: string) {
    super("failed", message);
    this.info = info;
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
  /** Set by the extension, not dc: the delegate this file needs and that the panel can offer to download. */
  downloadableDelegate?: DelegateInfo;
}

export interface Diagnostic {
  file: string;
  line: number;
  column: number;
  severity: "error" | "warning";
  code: string;
  message: string;
  /** On `missing-delegate`, and on a `delegate-failed` that a download would fix. */
  delegate?: DelegateInfo;
}

export interface LintResult {
  schemaVersion: number;
  diagnostics: Diagnostic[];
  summary: { errors: number; warnings: number };
  /** The delegates named by diagnostics, one per name. Computed here, not printed by dc. */
  missingDelegates: DelegateInfo[];
}

export interface Options {
  path: string;
  gitRoot: boolean;
  timeoutMs?: number;
  run?: Runner;
  /** Extra environment for dc, such as `DC_DELEGATE_DIR`. */
  env?: Record<string, string>;
  /** The editor's language id, passed as `--language-id` (dc ignores ids it does not know). */
  languageId?: string;
  /** A dc language name, passed as `--lang`; wins over `languageId`. */
  lang?: string;
}

/** A call may start a language delegate, whose cold start (UPX, Windows) is slower than dc alone. */
const DEFAULT_TIMEOUT_MS = 15000;

export const spawnRunner: Runner = (cmd, args, opts) =>
  new Promise((resolve, reject) => {
    const env = opts.env ? { ...process.env, ...opts.env } : process.env;
    const child = spawn(cmd, args, { cwd: opts.cwd, env, stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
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

/** `--lang` (which wins) or `--language-id`, for the calls on a single buffer that accept them. */
function languageArgs(o: Options): string[] {
  if (o.lang) return ["--lang", o.lang];
  if (o.languageId) return ["--language-id", o.languageId];
  return [];
}

function runOpts(o: Options, cwd: string, stdin?: string): RunOptions {
  return { cwd, stdin, timeoutMs: o.timeoutMs ?? DEFAULT_TIMEOUT_MS, ...(o.env ? { env: o.env } : {}) };
}

function isDelegateInfo(v: unknown): v is DelegateInfo {
  if (typeof v !== "object" || v === null) return false;
  const d = v as Record<string, unknown>;
  return ["name", "language", "version", "asset", "url"].every((k) => typeof d[k] === "string");
}

function tryJson(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

/** The delegate to offer for a `dc` error or diagnostic, keeping only known fields: the code alone decides `broken`. */
function delegateFrom(code: unknown, delegate: unknown, reason: string): DelegateInfo | undefined {
  if ((code !== "missing-delegate" && code !== "delegate-failed") || !isDelegateInfo(delegate)) return undefined;
  const { name, language, version, asset, url } = delegate;
  const info = { name, language, version, asset, url };
  return code === "delegate-failed" ? { ...info, broken: true, reason } : info;
}

/**
 * Exit 2 from `dc show` may carry `{"error":{"code","message","delegate"?}}` on stdout. A missing delegate becomes a
 * MissingDelegateError, as does a failed one that names what to download; a failed one without that is a plain "failed"
 * error with dc's message. Anything else is an ordinary failure.
 */
function showFailure(r: RunResult): DcError {
  const v = r.code === 2 ? tryJson(r.stdout) : undefined;
  const err = typeof v === "object" && v !== null ? (v as { error?: unknown }).error : undefined;
  if (typeof err === "object" && err !== null) {
    const { code, message, delegate } = err as { code?: unknown; message?: unknown; delegate?: unknown };
    if (typeof message === "string") {
      const info = delegateFrom(code, delegate, message);
      if (info) return new MissingDelegateError(info, message);
      if (code === "delegate-failed") return new DcError("failed", `dc show: ${message}`);
    }
  }
  return failure(r, "dc show");
}

/** `dc show <file>:<line> --stdin`, with the buffer text on stdin. Exit code 0 is the only success. */
export async function show(o: Options, cwd: string, file: string, line: number, text: string): Promise<ShowResult> {
  const args = ["show", `${file}:${line}`, "--stdin", ...languageArgs(o), ...(o.gitRoot ? ["--git-root"] : [])];
  const r = await (o.run ?? spawnRunner)(o.path, args, runOpts(o, cwd, text));
  if (r.code !== 0) throw showFailure(r);
  return parseJson<ShowResult>(r, "dc show");
}

/**
 * Exit 0 is clean, 1 is findings with errors. Exit 2 with a JSON report means a file could not be checked (a missing
 * or failed delegate, a bad language override): its findings are a result. Exit 2 without JSON, or any other code,
 * is a failure.
 */
function lintResult(r: RunResult): LintResult {
  if (r.code === 2 && tryJson(r.stdout) === undefined) throw failure(r, "dc lint");
  if (r.code !== 0 && r.code !== 1 && r.code !== 2) throw failure(r, "dc lint");
  const v = parseJson<LintResult>(r, "dc lint");
  if (!Array.isArray(v.diagnostics)) throw new DcError("bad-output", "dc lint: dc output has no diagnostics list");
  const seen = new Map<string, DelegateInfo>();
  for (const d of v.diagnostics) {
    const info = delegateFrom(d.code, d.delegate, d.message);
    d.delegate = info;
    if (info && !seen.has(info.name)) seen.set(info.name, info);
  }
  return { ...v, missingDelegates: [...seen.values()] };
}

/** `dc lint --format json --stdin-filename <file>`. */
export async function lintBuffer(o: Options, cwd: string, file: string, text: string): Promise<LintResult> {
  const args = ["lint", "--format", "json", "--stdin-filename", file, ...languageArgs(o), ...(o.gitRoot ? ["--git-root"] : [])];
  return lintResult(await (o.run ?? spawnRunner)(o.path, args, runOpts(o, cwd, text)));
}

/** `dc lint --format json <path>` on a file as it is on disk, for sidecars. dc refuses `--lang` with paths. */
export async function lintDisk(o: Options, cwd: string, file: string): Promise<LintResult> {
  const args = ["lint", "--format", "json", ...(o.gitRoot ? ["--git-root"] : []), file];
  return lintResult(await (o.run ?? spawnRunner)(o.path, args, runOpts(o, cwd)));
}

/**
 * Which language flags to pass for a document. A `.h` file is claimed by both c and cpp, so the `dc.headerLanguage`
 * setting decides it; otherwise the editor's language id, unless it is the meaningless "plaintext".
 */
export function languageOptions(
  file: string,
  languageId: string | undefined,
  headerLanguage: string,
): { lang?: string; languageId?: string } {
  if (file.toLowerCase().endsWith(".h")) return { lang: headerLanguage };
  if (languageId && languageId !== "plaintext") return { languageId };
  return {};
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
