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

/** The id a block of entry lines (as `takeEntry` returns them, key at indent 0 after any comments) is for. */
function blockId(block: string[]): string | undefined {
  const key = block.find((l) => !isBlank(l) && !/^\s*#/.test(l));
  const m = key ? KEY_LINE.exec(key) : null;
  return m ? (m[2] ?? m[3] ?? m[4] ?? m[5]) : undefined;
}

/**
 * Puts an entry (`block`, its lines with the key at indent 0, as `takeEntry` returns them) into a sidecar and sorts the
 * result. A per-file sidecar gets it at the top level. A per-directory sidecar gets it under the key of `relPath` (created
 * when missing), after the metadata document if there is one. `line` and `column` point at the first body line.
 */
export function putEntry(text: string, kind: SidecarKind, relPath: string, block: string[]): AddResult {
  const { lines: all, eol } = splitLines(text);
  // A final newline shows up as a last empty element; work without it and put it back.
  const lines = text === "" ? [] : all[all.length - 1] === "" ? all.slice(0, -1) : all;
  const id = blockId(block);
  if (id === undefined) throw new Error("putEntry: the block has no key");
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
  const pad = " ".repeat(indent);
  added.push(...block.map((l) => (l === "" ? l : pad + l)));
  lines.splice(insertAt, 0, ...added);
  const sorted = sortSidecar(lines.join(eol) + eol, kind);
  const at = Math.max(0, findEntry(splitLines(sorted).lines, id, kind === "dir" ? relPath : undefined));
  return { text: sorted, line: at + 1, column: indent + 2, existed: false };
}

/** Adds an empty entry for `id` (see putEntry). */
export function addEntry(text: string, kind: SidecarKind, id: string, relPath: string): AddResult {
  return putEntry(text, kind, relPath, entryLines(id, 0));
}

export interface TakeResult {
  /** The text without the entry, sorted. Unchanged when `removed` is false. */
  text: string;
  /** False when the id had no entry. */
  removed: boolean;
  /** The entry's lines (the comment lines directly above its key, the key and its whole comment), key at indent 0. */
  block: string[];
}

/** Takes the entry for `id` out; in a per-directory sidecar also its file key once that is empty. */
export function takeEntry(text: string, kind: SidecarKind, id: string, relPath: string): TakeResult {
  const { lines, eol } = splitLines(text);
  const at = findEntry(lines, id, kind === "dir" ? relPath : undefined);
  if (at < 0) return { text, removed: false, block: [] };
  const base = indentOf(lines[at]);
  let start = at;
  while (start > 0 && /^\s*#/.test(lines[start - 1]) && indentOf(lines[start - 1]) === base) start--;
  const end = blockEnd(lines, at);
  const block = lines.slice(start, end + 1).map((l) => l.slice(Math.min(base, indentOf(l))));
  lines.splice(start, end - start + 1);
  if (kind === "dir") {
    const fileKey = findFileKey(lines, relPath);
    if (fileKey >= 0) {
      const fend = blockEnd(lines, fileKey);
      const empty = lines.slice(fileKey + 1, fend + 1).every((l) => isBlank(l) || l.trimStart().startsWith("#"));
      if (empty) lines.splice(fileKey, fend - fileKey + 1);
    }
  }
  return { text: sortSidecar(lines.join(eol), kind), removed: true, block };
}

export interface RemoveResult {
  text: string;
  /** False when the id had no entry; the text is then unchanged. */
  removed: boolean;
}

/** Removes the entry for `id` (with its whole comment); in a per-directory sidecar also its file key once that is empty. */
export function removeEntry(text: string, kind: SidecarKind, id: string, relPath: string): RemoveResult {
  const { text: out, removed } = takeEntry(text, kind, id, relPath);
  return { text: out, removed };
}

/** True when the sidecar has an entry for `id` (for `relPath` in a per-directory sidecar). */
export function hasEntry(text: string, kind: SidecarKind, id: string, relPath: string): boolean {
  return findEntry(splitLines(text).lines, id, kind === "dir" ? relPath : undefined) >= 0;
}

/** Renames the key of an entry (written quoted) and sorts. Unchanged, with `renamed` false, when there is no such entry. */
export function renameEntry(text: string, kind: SidecarKind, oldId: string, newId: string, relPath: string): { text: string; renamed: boolean } {
  const { lines, eol } = splitLines(text);
  const at = findEntry(lines, oldId, kind === "dir" ? relPath : undefined);
  if (at < 0) return { text, renamed: false };
  const esc = escapeRe(oldId);
  lines[at] = lines[at].replace(new RegExp(`^( *)(["']?)${esc}\\2(\\s*:)`), (_m, pad: string, _q: string, colon: string) => `${pad}${quote(newId)}${colon}`);
  return { text: sortSidecar(lines.join(eol), kind), renamed: true };
}

interface SortEntry {
  key: string;
  lines: string[];
  /** Empty lines after the entry. */
  gap: string[];
}

/**
 * Sorts the entries of one region whose keys sit at indent `level`. Comment lines directly above an entry travel with it,
 * and so do the empty lines after it. With `nested`, the entries are file keys and their own ids are sorted too.
 */
function sortRegion(lines: string[], level: number, nested: boolean): string[] {
  const preamble: string[] = [];
  const entries: SortEntry[] = [];
  let pending: string[] = [];
  let cur: SortEntry | undefined;
  for (const line of lines) {
    if (isBlank(line) && line.length <= level) {
      (cur && pending.length === 0 ? cur.gap : pending).push(line);
      continue;
    }
    const ind = indentOf(line);
    if (/^\s*#/.test(line) && ind <= level) {
      pending.push(line);
      continue;
    }
    const m = ind === level ? KEY_LINE.exec(line) : null;
    if (m) {
      cur = { key: m[2] ?? m[3] ?? m[4] ?? m[5], lines: [...pending, line], gap: [] };
      entries.push(cur);
      pending = [];
      continue;
    }
    if (cur) {
      cur.lines.push(...cur.gap, ...pending, line);
      cur.gap = [];
    } else {
      preamble.push(...pending, line);
    }
    pending = [];
  }
  if (entries.length === 0) return lines;
  if (nested) {
    for (const e of entries) {
      const head = e.lines.findIndex((l) => !/^\s*#/.test(l));
      const body = e.lines.slice(head + 1);
      const first = body.find((l) => !isBlank(l) && !/^\s*#/.test(l));
      if (first) e.lines = [...e.lines.slice(0, head + 1), ...sortRegion(body, indentOf(first), false)];
    }
  }
  const lastGap = entries[entries.length - 1].gap;
  const order = entries
    .map((e, i) => ({ e, i }))
    .sort((a, b) => cmp(a.e.key, b.e.key) || a.i - b.i)
    .map((x) => x.e);
  const out = [...preamble];
  order.forEach((e, i) => out.push(...e.lines, ...(i === order.length - 1 ? lastGap : e.gap)));
  return [...out, ...pending];
}

/** Case-insensitive order, with the case-sensitive one as the tiebreak. */
function cmp(a: string, b: string): number {
  const la = a.toLowerCase();
  const lb = b.toLowerCase();
  return la < lb ? -1 : la > lb ? 1 : a < b ? -1 : a > b ? 1 : 0;
}

/**
 * Sorts a sidecar's keys: the ids of a per-file sidecar; the file keys, and the ids under each, of a per-directory one. The
 * metadata document stays first. Line based like the other edits, so the user's formatting survives; sorting twice changes
 * nothing.
 */
export function sortSidecar(text: string, kind: SidecarKind): string {
  if (text.trim() === "") return text;
  const { lines, eol } = splitLines(text);
  const final = lines[lines.length - 1] === "";
  if (final) lines.pop();
  const start = commentsStart(lines);
  const sorted = [...lines.slice(0, start), ...sortRegion(lines.slice(start), 0, kind === "dir")];
  return sorted.join(eol) + (final ? eol : "");
}

/** The source file a per-file sidecar `.<name>.dc.yaml` is for, as a path next to it; undefined for other names. */
export function sourceOfFileSidecar(sidecar: string): string | undefined {
  const base = path.basename(sidecar);
  const m = /^\.(.+)\.dc\.yaml$/.exec(base);
  return m ? path.join(path.dirname(sidecar), m[1]) : undefined;
}

export interface SidecarKey {
  /** `file`: a file path key of a per-directory sidecar. `id`: a comment id. */
  role: "file" | "id";
  /** The key without quotes. */
  text: string;
  /** For an `id` in a per-directory sidecar, the file path key it sits under. */
  file?: string;
  /** 0-based line and columns of the key text, without its quotes. */
  line: number;
  start: number;
  end: number;
}

const KEY_LINE = /^( *)(?:"((?:[^"\\]|\\.)*)"|'((?:[^']|'')*)'|([^\s#:"'\-][^:#]*?)|(-[^\s:#][^:#]*?))\s*:(?:\s+(.*))?$/;

/**
 * The file-path and id keys of a sidecar's comments document, for making them links. Lines in the body of a `|` or `>`
 * block scalar are never keys, however much they look like one.
 */
export function scanSidecarKeys(lines: string[], kind: SidecarKind): SidecarKey[] {
  const out: SidecarKey[] = [];
  let file: string | undefined;
  let childIndent = -1;
  let skipBelow = -1; // inside a block scalar whose key has this indent
  for (let i = commentsStart(lines); i < lines.length; i++) {
    const line = lines[i];
    if (isBlank(line) || /^\s*#/.test(line)) continue;
    const indent = indentOf(line);
    if (skipBelow >= 0) {
      if (indent > skipBelow) continue;
      skipBelow = -1;
    }
    const m = KEY_LINE.exec(line);
    if (!m) continue;
    const quoted = m[2] !== undefined || m[3] !== undefined;
    const text = m[2] ?? m[3] ?? m[4] ?? m[5];
    const value = (m[6] ?? "").trim();
    const start = indent + (quoted ? 1 : 0);
    const key = { text, line: i, start, end: start + text.length };
    if (/^[|>]/.test(value)) skipBelow = indent;
    if (kind === "file") {
      if (indent === 0) out.push({ role: "id", ...key });
    } else if (indent === 0) {
      file = text;
      childIndent = -1;
      out.push({ role: "file", ...key });
    } else if (file !== undefined) {
      if (childIndent < 0) childIndent = indent;
      if (indent === childIndent) out.push({ role: "id", file, ...key });
    }
  }
  return out;
}

export interface OutlineNode {
  role: "file" | "id";
  name: string;
  /** What the comment starts with: the inline value, or the first line of a block, cut to 80 characters. */
  detail: string;
  /** 0-based line and columns of the key text (what the editor selects). */
  line: number;
  start: number;
  end: number;
  /** The last line of the entry's block. */
  endLine: number;
  children: OutlineNode[];
}

function summaryOf(lines: string[], keyLine: number, endLine: number): string {
  const value = (KEY_LINE.exec(lines[keyLine])?.[6] ?? "").trim();
  let text = value;
  if (/^[|>]/.test(value) || value === "") {
    text = lines.slice(keyLine + 1, endLine + 1).find((l) => !isBlank(l))?.trim() ?? "";
  }
  return text.length > 80 ? `${text.slice(0, 79)}\u2026` : text;
}

/** The outline of a sidecar for the editor: files with their ids (per-directory), or just the ids (per-file). */
export function sidecarOutline(lines: string[], kind: SidecarKind): OutlineNode[] {
  const roots: OutlineNode[] = [];
  let currentFile: OutlineNode | undefined;
  for (const k of scanSidecarKeys(lines, kind)) {
    const endLine = blockEnd(lines, k.line);
    const node: OutlineNode = {
      role: k.role,
      name: k.text,
      detail: k.role === "id" ? summaryOf(lines, k.line, endLine) : "",
      line: k.line,
      start: k.start,
      end: k.end,
      endLine,
      children: [],
    };
    if (k.role === "file") {
      currentFile = node;
      roots.push(node);
    } else if (kind === "dir" && currentFile) {
      currentFile.children.push(node);
    } else {
      roots.push(node);
    }
  }
  return roots;
}
