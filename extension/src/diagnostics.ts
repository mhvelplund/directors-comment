import * as path from "node:path";
import * as vscode from "vscode";
import { debounce } from "./cache.ts";
import * as dc from "./dc.ts";
import { missingDelegateNotice } from "./delegates.ts";
import { report, type Service } from "./service.ts";

/** Publishes `dc lint` findings as editor diagnostics, for unsaved text as well as saved. */
export function registerDiagnostics(svc: Service, out: vscode.OutputChannel): vscode.Disposable & { relintAll(): void } {
  const collection = vscode.languages.createDiagnosticCollection("dc");
  const latest = new Map<string, number>();

  async function lint(doc: vscode.TextDocument): Promise<void> {
    if (doc.uri.scheme !== "file") return;
    const key = doc.uri.toString();
    const version = doc.version;
    latest.set(key, version);
    const cwd = svc.cwdFor(doc);
    try {
      const sidecar = dc.isSidecarName(path.basename(doc.uri.fsPath));
      // Sidecars are linted as saved, because dc reads them from disk. Sources are linted from the buffer.
      const r = sidecar
        ? await dc.lintDisk(svc.options(), cwd, doc.uri.fsPath)
        : await dc.lintBuffer(svc.options(doc), cwd, doc.uri.fsPath, doc.getText());
      if (latest.get(key) !== version || doc.isClosed) return; // a newer edit superseded this run
      // A missing delegate, or a broken one that can be replaced, is one Information diagnostic on line 1 saying the file's comments are not read; the panel
      // links to the download (see delegateUi.ts).
      for (const info of r.missingDelegates) svc.onMissingDelegate(info);
      const here = path.resolve(doc.uri.fsPath);
      const items: vscode.Diagnostic[] = [];
      for (const f of r.diagnostics) {
        if (path.resolve(cwd, f.file) !== here) continue;
        const notice = f.delegate ? missingDelegateNotice(f.delegate) : undefined;
        if (notice && !items.some((d) => d.code === f.code)) {
          const d = new vscode.Diagnostic(new vscode.Range(0, 0, 0, doc.lineAt(0).text.length), notice, vscode.DiagnosticSeverity.Information);
          d.code = f.code;
          d.source = "dc";
          items.push(d);
        }
        // "unsupported" only says dc has no tokenizer for this file type, which is not worth a squiggle.
        if (f.code === "unsupported" || f.code === "missing-delegate" || notice) continue;
        const line = Math.min(Math.max(f.line - 1, 0), Math.max(doc.lineCount - 1, 0));
        const text = doc.lineAt(line).text;
        const col = dc.columnToUtf16(text, f.column);
        const range = new vscode.Range(line, col, line, Math.max(text.length, col));
        const d = new vscode.Diagnostic(
          range,
          f.message,
          f.severity === "error" ? vscode.DiagnosticSeverity.Error : vscode.DiagnosticSeverity.Warning,
        );
        d.code = f.code;
        d.source = "dc";
        items.push(d);
      }
      collection.set(doc.uri, items);
    } catch (e) {
      report(out, e);
    }
  }

  // One debounce per document, so an edit in one file does not cancel a pending lint of another.
  const timers = new Map<string, (doc: vscode.TextDocument) => void>();
  const later = (doc: vscode.TextDocument) => {
    const key = doc.uri.toString();
    let f = timers.get(key);
    if (!f) {
      f = debounce((d: vscode.TextDocument) => void lint(d), () => svc.debounceMs());
      timers.set(key, f);
    }
    f(doc);
  };
  const subs = [
    collection,
    vscode.workspace.onDidOpenTextDocument((d) => void lint(d)),
    vscode.workspace.onDidChangeTextDocument((e) => e.contentChanges.length && later(e.document)),
    vscode.workspace.onDidSaveTextDocument((d) => void lint(d)),
    vscode.workspace.onDidCloseTextDocument((d) => {
      latest.delete(d.uri.toString());
      timers.delete(d.uri.toString());
      collection.delete(d.uri);
    }),
  ];
  vscode.workspace.textDocuments.forEach((d) => void lint(d));
  const all = vscode.Disposable.from(...subs);
  return Object.assign(all, { relintAll: () => vscode.workspace.textDocuments.forEach((d) => void lint(d)) });
}
