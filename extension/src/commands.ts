import * as path from "node:path";
import * as vscode from "vscode";
import { applyInsertions, delimitersFor, generateId, ID_PATTERN, planInsertion } from "./anchors.ts";
import * as dc from "./dc.ts";
import { report, type Service } from "./service.ts";

export function registerCommands(svc: Service, out: vscode.OutputChannel): vscode.Disposable {
  return vscode.Disposable.from(
    vscode.commands.registerCommand("dc.goToComment", () => goToComment(svc, out)),
    vscode.commands.registerCommand("dc.insertAnchor", () => insertAnchor(svc, out)),
  );
}

/** Opens the sidecar entry of a comment covering the cursor; asks which one when several cover it. */
async function goToComment(svc: Service, out: vscode.OutputChannel): Promise<void> {
  const ed = vscode.window.activeTextEditor;
  if (!ed || !svc.supports(ed.document)) return void vscode.window.showInformationMessage("No source file is active.");
  try {
    const r = await svc.showAt(ed.document, ed.selection.active.line + 1);
    if (r.comments.length === 0) return void vscode.window.showInformationMessage("No director's comment covers this line.");
    let pick = r.comments[0];
    if (r.comments.length > 1) {
      const chosen = await vscode.window.showQuickPick(
        r.comments.map((c) => ({
          label: c.id,
          description: `${c.kind}, lines ${c.startLine}\u2013${c.endLine}`,
          detail: c.summary ?? "No comment in any sidecar",
          c,
        })),
        { placeHolder: "Go to which comment?" },
      );
      if (!chosen) return;
      pick = chosen.c;
    }
    if (!pick.source) return void vscode.window.showInformationMessage(`Anchor ${pick.id} has no comment in any sidecar yet.`);
    const file = vscode.Uri.file(path.resolve(svc.cwdFor(ed.document), pick.source));
    const doc = await vscode.workspace.openTextDocument(file);
    const line = findKeyLine(doc.getText().split(/\r?\n/), pick.id);
    const pos = new vscode.Position(line, 0);
    await vscode.window.showTextDocument(doc, { selection: new vscode.Range(pos, pos) });
  } catch (e) {
    report(out, e);
  }
}

/** The line of a YAML key, quoted or not; 0 when it is not found. */
export function findKeyLine(lines: string[], id: string): number {
  const esc = id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const re = new RegExp(`^\\s*(?:"${esc}"|'${esc}'|${esc})\\s*:`);
  const i = lines.findIndex((l) => re.test(l));
  return i < 0 ? 0 : i;
}

/** Inserts a point anchor at the cursor, or a span around the selected lines, and checks it with dc lint. */
async function insertAnchor(svc: Service, out: vscode.OutputChannel): Promise<void> {
  const ed = vscode.window.activeTextEditor;
  if (!ed || !svc.supports(ed.document)) return void vscode.window.showInformationMessage("No source file is active.");
  const doc = ed.document;
  const delims = delimitersFor(doc.languageId);
  if (!delims) return void vscode.window.showWarningMessage(`No comment syntax known for ${doc.languageId}; cannot insert an anchor.`);
  const suggested = generateId();
  const id = await vscode.window.showInputBox({
    prompt: "Anchor id (letters, digits, _ and -)",
    value: suggested,
    validateInput: (v) => (ID_PATTERN.test(v) ? undefined : "Use only letters, digits, _ and -"),
  });
  if (!id) return;
  const sel = ed.selection;
  const lines = doc.getText().split(/\r?\n/);
  const plan = planInsertion(
    lines,
    { startLine: sel.start.line, endLine: sel.end.line, empty: sel.isEmpty, endsAtLineStart: !sel.isEmpty && sel.end.character === 0 },
    delims,
    id,
  );
  // Check the result before touching the editor: a bad anchor should never land in the file.
  try {
    const here = path.resolve(doc.uri.fsPath);
    const errorsOf = (r: dc.LintResult) =>
      r.diagnostics.filter((d) => d.severity === "error" && path.resolve(svc.cwdFor(doc), d.file) === here);
    const current = await dc.lintBuffer(svc.options(doc), svc.cwdFor(doc), doc.uri.fsPath, doc.getText());
    // Without its delegate dc cannot check the file at all, so the anchor could not be verified.
    const missing = current.missingDelegates[0];
    if (missing) {
      svc.onMissingDelegate(missing);
      return void vscode.window.showErrorMessage(`Not inserted: dc cannot check this file until ${missing.name} is installed (run "Director's Comments: Download Missing Language Delegate").`);
    }
    // Errors the file already had do not block the insertion; only ones the new anchor would add.
    const before = errorsOf(current);
    const after = errorsOf(await dc.lintBuffer(svc.options(doc), svc.cwdFor(doc), doc.uri.fsPath, applyInsertions(doc.getText(), plan)));
    const bad = after.find((d) => !before.some((b) => b.code === d.code && b.message === d.message));
    if (bad) return void vscode.window.showErrorMessage(`Not inserted: dc lint would report "${bad.message}" (line ${bad.line}).`);
  } catch (e) {
    report(out, e);
    return;
  }
  const eol = doc.eol === vscode.EndOfLine.CRLF ? "\r\n" : "\n";
  await ed.edit((b) => {
    for (const ins of plan) {
      if (ins.beforeLine >= doc.lineCount) {
        // Appending after the last line, which has no line break of its own: start a new line first.
        b.insert(doc.lineAt(doc.lineCount - 1).range.end, eol + ins.text);
      } else {
        b.insert(new vscode.Position(ins.beforeLine, 0), ins.text + eol);
      }
    }
  });
  const sidecar = `.${path.basename(doc.uri.fsPath)}.dc.yaml`;
  void vscode.window.showInformationMessage(`Inserted anchor ${id}. Add its comment to ${sidecar}.`);
}
