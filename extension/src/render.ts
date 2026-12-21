// Turns `dc show` results into HTML for the panel and markdown for hovers. No `vscode` import.
import MarkdownIt from "markdown-it";
import type { Comment, ShowResult } from "./dc.ts";

// `html: false` makes raw HTML in comments render as text, so a comment cannot inject markup into the webview.
const md = new MarkdownIt({ html: false, linkify: true });

function esc(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

function range(c: Comment): string {
  return c.startLine === c.endLine ? `line ${c.startLine}` : `lines ${c.startLine}\u2013${c.endLine}`;
}

function entry(c: Comment): string {
  const head = `<h3><code>${esc(c.id)}</code> <span class="meta">${c.kind}, ${range(c)}</span></h3>`;
  if (c.comment === null) {
    return `<section>${head}<p class="missing">No comment in any sidecar.</p></section>`;
  }
  // A command link (allowed in the panel for this one command): opens the sidecar at this comment's entry.
  const src = c.source
    ? `<p><a class="button" title="Open the sidecar at this comment" href="command:dc.openComment?${encodeURIComponent(JSON.stringify([c.id]))}">${esc(c.source)}</a></p>`
    : "";
  return `<section>${head}${md.render(c.comment)}${src}</section>`;
}

/** The body of the panel for the comments covering the cursor; `null` result means nothing to show yet. */
export function renderPanel(r: ShowResult | null): string {
  if (!r) return `<p class="meta">Move the cursor into annotated code.</p>`;
  const warn = r.warnings.map((w) => `<p class="warn">${esc(w)}</p>`).join("");
  // `info.name` was checked by the caller (problemWith) before it was set here; escaped anyway.
  const get = r.downloadableDelegate
    ? `<p><a class="button" href="command:dc.installDelegate?${encodeURIComponent(JSON.stringify([r.downloadableDelegate.name]))}">Download ${esc(r.downloadableDelegate.name)}</a></p>`
    : "";
  if (r.comments.length === 0) return `${warn}${get}<p class="meta">No comments cover line ${r.line}.</p>`;
  return warn + r.comments.map(entry).join("");
}

/** Markdown for a hover; the caller marks it untrusted so commands and raw HTML are not run. */
export function renderHover(r: ShowResult): string | null {
  if (r.comments.length === 0) return null;
  return r.comments
    .map((c) => {
      const title = `**${c.id}** (${c.kind}, ${range(c)})`;
      return c.comment === null ? `${title}\n\n_No comment in any sidecar._` : `${title}\n\n${c.comment.trim()}`;
    })
    .join("\n\n---\n\n");
}
