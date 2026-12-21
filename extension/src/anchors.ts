// Pure logic for inserting anchors. No `vscode` import, so it is tested directly.

export interface Delimiters {
  line?: string;
  block?: [string, string];
}

const SLASH: Delimiters = { line: "//" };
const HASH: Delimiters = { line: "#" };

/** Comment delimiters by VS Code language id. Languages not listed cannot get an inserted anchor. */
const TABLE: Record<string, Delimiters> = {
  rust: SLASH, go: SLASH, typescript: SLASH, typescriptreact: SLASH, javascript: SLASH, javascriptreact: SLASH,
  java: SLASH, c: SLASH, cpp: SLASH, csharp: SLASH, swift: SLASH, kotlin: SLASH, scala: SLASH, dart: SLASH,
  php: SLASH, jsonc: SLASH,
  python: HASH, ruby: HASH, shellscript: HASH, yaml: HASH, toml: HASH, perl: HASH, r: HASH, powershell: HASH,
  dockerfile: HASH, makefile: HASH,
  lua: { line: "--" }, sql: { line: "--" }, haskell: { line: "--" },
  css: { block: ["/*", "*/"] }, scss: { line: "//", block: ["/*", "*/"] },
  html: { block: ["<!--", "-->"] }, xml: { block: ["<!--", "-->"] }, markdown: { block: ["<!--", "-->"] },
};

export function delimitersFor(languageId: string): Delimiters | undefined {
  return TABLE[languageId];
}

const ID_CHARS = "abcdefghijklmnopqrstuvwxyz0123456789";

/** A short random id matching `[A-Za-z0-9_-]+`. `random` returns a number in [0, 1). */
export function generateId(random: () => number = Math.random): string {
  let s = "";
  for (let i = 0; i < 8; i++) s += ID_CHARS[Math.floor(random() * ID_CHARS.length)];
  return s;
}

export const ID_PATTERN = /^[A-Za-z0-9_-]+$/;

/** Wraps an anchor tag in a comment; an anchor must be alone in its comment. */
export function commentLine(d: Delimiters, tag: string): string {
  if (d.line) return `${d.line} ${tag}`;
  const [open, close] = d.block!;
  return `${open} ${tag} ${close}`;
}

export interface Insertion {
  /** 0-based line before which `text` is inserted as a new line; equals the line count to append. */
  beforeLine: number;
  text: string;
}

export interface SelectionLines {
  startLine: number;
  endLine: number;
  /** True when the selection is empty. */
  empty: boolean;
  /** True when a non-empty selection ends at column 0, so its last line is not really selected. */
  endsAtLineStart: boolean;
}

function indentOf(line: string): string {
  return /^[ \t]*/.exec(line)![0];
}

/**
 * Plans the lines to add for a point anchor (empty selection) or a span around the selected lines. Tags go on their own
 * lines, indented like the code they wrap. A point anchor targets the line after it, so it goes above the cursor line.
 */
export function planInsertion(lines: string[], sel: SelectionLines, d: Delimiters, id: string): Insertion[] {
  const first = sel.startLine;
  if (sel.empty) {
    return [{ beforeLine: first, text: indentOf(lines[first] ?? "") + commentLine(d, `<dc ${id}/>`) }];
  }
  let last = sel.endLine;
  if (sel.endsAtLineStart && last > first) last--;
  return [
    { beforeLine: first, text: indentOf(lines[first] ?? "") + commentLine(d, `<dc ${id}>`) },
    { beforeLine: last + 1, text: indentOf(lines[last] ?? "") + commentLine(d, `</dc ${id}>`) },
  ];
}

/** Applies insertions to the text, for checking the result with `dc lint` before the editor is touched. */
export function applyInsertions(text: string, plan: Insertion[]): string {
  const eol = text.includes("\r\n") ? "\r\n" : "\n";
  const lines = text.split(/\r?\n/);
  for (const ins of [...plan].sort((a, b) => b.beforeLine - a.beforeLine)) lines.splice(ins.beforeLine, 0, ins.text);
  return lines.join(eol);
}

export interface LineEdit {
  /** 0-based line. */
  line: number;
  /** The new text of the line, or null to delete the whole line. */
  text: string | null;
}

export interface RemovalPlan {
  edits: LineEdit[];
  /** Lines (1-based) that mention the anchor in a shape this does not know how to remove safely. */
  unrecognized: number[];
}

/** Openers tried when the language is unknown; an anchor is alone in its comment, so only the opener matters. */
const GENERIC: Delimiters[] = [{ line: "//" }, { line: "#" }, { line: "--" }, { line: ";" }, { line: "%" }, { block: ["/*", "*/"] }, { block: ["<!--", "-->"] }];

/**
 * Plans the removal of every tag of anchor `id` (`<dc id>`, `</dc id>`, `<dc id/>`; ids are case-sensitive, the tag name is
 * not). A tag alone on its line takes the line with it; a trailing anchor (`x = 1 // <dc 1/>`) loses only its comment.
 */
export function planRemoval(lines: string[], id: string, d: Delimiters | undefined): RemovalPlan {
  const tag = new RegExp(`<\\/?[dD][cC]\\s+${id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\s*\\/?>`);
  const pairs = (d ? [d] : GENERIC).flatMap((s): [string, string][] => [
    ...(s.line ? [[s.line, ""] as [string, string]] : []),
    ...(s.block ? [s.block] : []),
  ]);
  const edits: LineEdit[] = [];
  const unrecognized: number[] = [];
  lines.forEach((text, line) => {
    const m = tag.exec(text);
    if (!m) return;
    const before = text.slice(0, m.index);
    const after = text.slice(m.index + m[0].length);
    for (const [open, close] of pairs) {
      if (after.trim() !== close) continue;
      if (before.trim() === open) return void edits.push({ line, text: null });
      const trailing = new RegExp(`^(.*\\S)\\s*${open.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\s*$`).exec(before);
      if (trailing) return void edits.push({ line, text: trailing[1] });
    }
    unrecognized.push(line + 1);
  });
  return { edits, unrecognized };
}

/** Applies a removal plan to the text, for checking the result with `dc lint` before the editor is touched. */
export function applyRemovals(text: string, edits: LineEdit[]): string {
  const eol = text.includes("\r\n") ? "\r\n" : "\n";
  const lines = text.split(/\r?\n/);
  for (const e of [...edits].sort((a, b) => b.line - a.line)) {
    if (e.text === null) lines.splice(e.line, 1);
    else lines[e.line] = e.text;
  }
  return lines.join(eol);
}

export interface AnchorTag {
  id: string;
  /** True for `</dc id>`; opening and point tags are false. */
  closing: boolean;
  /** 0-based line and columns of the whole tag, `<dc id>`, `</dc id>` or `<dc id/>`. */
  line: number;
  start: number;
  end: number;
}

/**
 * Anchor-looking tags in comments, for making them links. Only tags after a comment opener on their line count, so a
 * string that mentions one is left alone; `dc` stays the authority on what is a comment (the link's command asks it).
 */
export function findAnchorTags(lines: string[], d: Delimiters | undefined): AnchorTag[] {
  if (!d) return [];
  const openers = [d.line, d.block?.[0]].filter((o): o is string => !!o);
  const out: AnchorTag[] = [];
  const re = /<\/?[dD][cC]\s+([A-Za-z0-9_-]+)\s*\/?>/g;
  lines.forEach((text, line) => {
    re.lastIndex = 0;
    for (let m = re.exec(text); m; m = re.exec(text)) {
      const before = text.slice(0, m.index);
      if (openers.some((o) => before.includes(o))) out.push({ id: m[1], closing: m[0].startsWith("</"), line, start: m.index, end: m.index + m[0].length });
    }
  });
  return out;
}

/** Renames the tags of anchor `oldId` to `newId` (`<dc old>`, `</dc old>`, `<dc old/>`; ids are case-sensitive). */
export function renameAnchors(lines: string[], oldId: string, newId: string): string[] {
  const tag = new RegExp(`(<\\/?[dD][cC]\\s+)${oldId.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(\\s*\\/?>)`, "g");
  return lines.map((l) => l.replace(tag, (_m, open: string, close: string) => `${open}${newId}${close}`));
}
