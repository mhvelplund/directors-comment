// Shared access to dc for the panel, hover, diagnostics and commands: settings, working directory and caching.
import * as path from "node:path";
import * as vscode from "vscode";
import { bundledName, ensureExecutable, resolveDcPath } from "./binary.ts";
import { Cache } from "./cache.ts";
import * as dc from "./dc.ts";

export class Service {
  private shows = new Cache<dc.ShowResult>();
  private generation = 0;

  private readonly extensionPath: string;

  constructor(extensionPath: string) {
    this.extensionPath = extensionPath;
    ensureExecutable(path.join(extensionPath, "bin", bundledName()));
  }

  options(): dc.Options {
    const c = vscode.workspace.getConfiguration("dc");
    return { path: resolveDcPath(c.get<string>("path"), this.extensionPath), gitRoot: c.get<boolean>("gitRoot", false) };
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
    const generation = this.generation;
    let r: dc.ShowResult;
    try {
      r = await dc.show(this.options(), this.cwdFor(doc), doc.uri.fsPath, line, doc.getText());
    } catch (e) {
      // A file type dc cannot scan (json, txt, ...) simply has no comments; it is not worth an error.
      if (e instanceof dc.DcError && e.kind === "failed" && e.message.includes("unsupported file type")) {
        return { schemaVersion: dc.SUPPORTED_SCHEMA_VERSION, file: doc.uri.fsPath, line, comments: [], warnings: [] };
      }
      throw e;
    }
    // An answer that was in flight when the cache was invalidated may predate the change, so it is not kept.
    if (generation === this.generation) this.shows.set(key, r);
    return r;
  }

  /** Sidecars changed on disk or a document was saved; cached answers may be stale. */
  invalidate(): void {
    this.generation++;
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
