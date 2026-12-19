// Shared access to dc for the panel, hover, diagnostics and commands: settings, working directory and caching.
import * as path from "node:path";
import * as vscode from "vscode";
import { Cache } from "./cache.ts";
import * as dc from "./dc.ts";

export class Service {
  private shows = new Cache<dc.ShowResult>();

  options(): dc.Options {
    const c = vscode.workspace.getConfiguration("dc");
    return { path: c.get<string>("path") || "dc", gitRoot: c.get<boolean>("gitRoot", false) };
  }

  debounceMs(): number {
    return vscode.workspace.getConfiguration("dc").get<number>("debounceMs", 250);
  }

  /** The directory dc runs in, so the paths in its output are relative to the workspace. */
  cwdFor(doc: vscode.TextDocument): string {
    return vscode.workspace.getWorkspaceFolder(doc.uri)?.uri.fsPath ?? path.dirname(doc.uri.fsPath);
  }

  /** Only real files can have sidecars. Untitled buffers and virtual file systems are skipped. */
  supports(doc: vscode.TextDocument): boolean {
    return doc.uri.scheme === "file" && !dc.isSidecarName(path.basename(doc.uri.fsPath));
  }

  /** Comments covering a 1-based line, from the unsaved text. Cached per document version and line. */
  async showAt(doc: vscode.TextDocument, line: number): Promise<dc.ShowResult> {
    const key = `${doc.uri.toString()}\n${doc.version}\n${line}`;
    const hit = this.shows.get(key);
    if (hit) return hit;
    const r = await dc.show(this.options(), this.cwdFor(doc), doc.uri.fsPath, line, doc.getText());
    this.shows.set(key, r);
    return r;
  }

  /** Sidecars changed on disk or a document was saved; cached answers may be stale. */
  invalidate(): void {
    this.shows.clear();
  }
}

/** Quiet failure: log the error once per message and let the caller carry on. */
const reported = new Set<string>();
export function report(out: vscode.OutputChannel, e: unknown): void {
  const msg = e instanceof Error ? e.message : String(e);
  out.appendLine(msg);
  if (e instanceof dc.DcError && (e.kind === "not-found" || e.kind === "version") && !reported.has(msg)) {
    reported.add(msg);
    void vscode.window.showErrorMessage(`Director's Comments: ${msg}`, "Open Settings").then((c) => {
      if (c) void vscode.commands.executeCommand("workbench.action.openSettings", "dc.path");
    });
  }
}
