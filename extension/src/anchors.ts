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
