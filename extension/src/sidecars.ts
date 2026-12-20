// Pure text edits on sidecar files, and the choice of which sidecar a new comment goes into. No `vscode` import, so it is
// tested directly. The edits are line based on purpose: they keep the user's formatting, which a YAML round trip would not.
import * as path from "node:path";

export type SidecarKind = "file" | "dir";

export interface SidecarChoice {
  /** Absolute path of the sidecar. */
  path: string;
  kind: SidecarKind;
  /** True when the file does not exist yet and must be created. */
  isNew: boolean;
}

/** The only file system access the choice needs; injected so tests need no disk. */
export interface SidecarIo {
  exists(p: string): boolean;
}

/** True for the name of a per-directory sidecar, `.dc.yaml`. */
export function isDirSidecar(file: string): boolean {
  return path.basename(file) === ".dc.yaml";
}

/**
 * The sidecar a new comment for `file` goes into: the first one that exists in the order dc resolves ids (the file's own
 * sidecar, the directory's `.dc.yaml`, then each parent's, nearest first), or else the file's own sidecar, to be created.
 * This mirrors the CLI's resolution (spec, Resolution) because `dc` cannot yet name the sidecar for a new id; the test in
 * test/sidecars.test.ts pins the order. The walk ends after a directory holding `.git` when `gitRoot` is set. A `root: true` marker needs no check: the first
 * existing sidecar wins, so the walk never gets past one.
 */
export function chooseSidecar(file: string, io: SidecarIo, gitRoot: boolean): SidecarChoice {
  const own = path.join(path.dirname(file), `.${path.basename(file)}.dc.yaml`);
  if (io.exists(own)) return { path: own, kind: "file", isNew: false };
  let dir = path.dirname(file);
  for (;;) {
    const candidate = path.join(dir, ".dc.yaml");
    if (io.exists(candidate)) return { path: candidate, kind: "dir", isNew: false };
    if (gitRoot && io.exists(path.join(dir, ".git"))) break;
    const parent = path.dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
  return { path: own, kind: "file", isNew: true };
}

/** The key a per-directory sidecar uses for `file`: relative to the sidecar's directory, with `/` on every platform. */
export function relPathFor(sidecar: string, file: string): string {
  return path.relative(path.dirname(sidecar), file).split(path.sep).join("/");
}

function splitLines(text: string): { lines: string[]; eol: string } {
  return { lines: text.split(/\r?\n/), eol: text.includes("\r\n") ? "\r\n" : "\n" };
}

function escapeRe(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function quote(s: string): string {
  return `"${s.replace(/\\/g, "\\\\").replace(/"/g, '\\"')}"`;
}

function indentOf(line: string): number {
  return /^ */.exec(line)![0].length;
}

function isBlank(line: string): boolean {
  return line.trim() === "";
}

function keyRegex(key: string): RegExp {
  const esc = escapeRe(key);
  return new RegExp(`^( *)(?:"${esc}"|'${esc}'|${esc})\\s*:`);
}

/** First line of the comments document: after the metadata document and its `---`, when there is one. */
function commentsStart(lines: string[]): number {
  const sep = lines.findIndex((l) => /^---\s*$/.test(l));
  return sep < 0 ? 0 : sep + 1;
}

/** The last line of the block that starts at `keyLine`: its deeper-indented and blank lines, minus trailing blanks. */
function blockEnd(lines: string[], keyLine: number): number {
  const base = indentOf(lines[keyLine]);
  let end = keyLine;
  for (let i = keyLine + 1; i < lines.length; i++) {
    if (isBlank(lines[i])) continue;
    if (indentOf(lines[i]) <= base) break;
    end = i;
  }
  return end;
}

/** Index of a file's key in a per-directory sidecar, or -1. Only top-level keys of the comments document count. */
function findFileKey(lines: string[], relPath: string): number {
  const re = keyRegex(relPath.replace(/^\.\//, ""));
  const alt = keyRegex(`./${relPath.replace(/^\.\//, "")}`);
  for (let i = commentsStart(lines); i < lines.length; i++) {
    const m = re.exec(lines[i]) ?? alt.exec(lines[i]);
    if (m && m[1].length === 0) return i;
  }
  return -1;
}

/**
 * The 0-based line of the key for `id`; 0 when there is none. With `relPath` (a per-directory sidecar) only the entries
 * of that file are searched.
 */
export function findKeyLine(lines: string[], id: string, relPath?: string): number {
  const found = findEntry(lines, id, relPath);
  return found < 0 ? 0 : found;
}

function findEntry(lines: string[], id: string, relPath?: string): number {
  const re = keyRegex(id);
  if (relPath === undefined) {
    // A per-file sidecar has the ids at the top level; a lenient search also finds them when the layout is unknown.
    for (let i = 0; i < lines.length; i++) if (re.exec(lines[i])?.[1].length === 0) return i;
    return -1;
  }
  const fileKey = findFileKey(lines, relPath);
  if (fileKey < 0) return -1;
  const end = blockEnd(lines, fileKey);
  // Only keys at the entries' own indent count: a deeper line is the body of some comment, not an id.
  const first = lines.slice(fileKey + 1, end + 1).find((l) => !isBlank(l));
  const indent = first ? indentOf(first) : 0;
  for (let i = fileKey + 1; i <= end; i++) if (re.exec(lines[i])?.[1].length === indent) return i;
  return -1;
}

export interface AddResult {
  text: string;
  /** Where to put the cursor: the first body line of the entry (or its key when the entry already existed). */
  line: number;
  column: number;
  /** True when the id already had an entry; the text is then unchanged. */
  existed: boolean;
}

/** An empty entry for `id`: a quoted key (so a number-like id stays a string) and an empty literal block to type in. */
function entryLines(id: string, indent: number): string[] {
  const pad = " ".repeat(indent);
  return [`${pad}${quote(id)}: |`, `${pad}  `];
}

/**
 * Adds an empty entry for `id`. A per-file sidecar gets it at the end. A per-directory sidecar gets it under the key of
 * `relPath` (created at the end when missing), after the metadata document if there is one.
 */
export function addEntry(text: string, kind: SidecarKind, id: string, relPath: string): AddResult {
  const { lines: all, eol } = splitLines(text);
  // A final newline shows up as a last empty element; work without it and put it back.
  const lines = text === "" ? [] : all[all.length - 1] === "" ? all.slice(0, -1) : all;
  const existing = findEntry(lines, id, kind === "dir" ? relPath : undefined);
  if (existing >= 0) return { text, line: existing, column: 0, existed: true };

  let insertAt = lines.length;
  let indent = 0;
  const added: string[] = [];
  if (kind === "dir") {
    const fileKey = findFileKey(lines, relPath);
    if (fileKey >= 0) {
      insertAt = blockEnd(lines, fileKey) + 1;
      const child = lines.slice(fileKey + 1, insertAt).find((l) => !isBlank(l));
      indent = child ? indentOf(child) : 2;
    } else {
      added.push(`${quote(relPath)}:`);
      indent = 2;
    }
  }
  added.push(...entryLines(id, indent));
  lines.splice(insertAt, 0, ...added);
  const line = insertAt + added.length - 1;
  return { text: lines.join(eol) + eol, line, column: indent + 2, existed: false };
}

export interface RemoveResult {
  text: string;
  /** False when the id had no entry; the text is then unchanged. */
  removed: boolean;
}

/** Removes the entry for `id` (with its whole comment); in a per-directory sidecar also its file key once that is empty. */
export function removeEntry(text: string, kind: SidecarKind, id: string, relPath: string): RemoveResult {
  const { lines, eol } = splitLines(text);
  const at = findEntry(lines, id, kind === "dir" ? relPath : undefined);
  if (at < 0) return { text, removed: false };
  lines.splice(at, blockEnd(lines, at) - at + 1);
  if (kind === "dir") {
    const fileKey = findFileKey(lines, relPath);
    if (fileKey >= 0) {
      const end = blockEnd(lines, fileKey);
      const empty = lines.slice(fileKey + 1, end + 1).every((l) => isBlank(l) || l.trimStart().startsWith("#"));
      if (empty) lines.splice(fileKey, end - fileKey + 1);
    }
  }
  return { text: lines.join(eol), removed: true };
}
