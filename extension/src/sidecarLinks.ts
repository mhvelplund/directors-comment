import * as path from "node:path";
import * as vscode from "vscode";
import { findAnchorTags, delimitersFor } from "./anchors.ts";
import { isDirSidecar, scanSidecarKeys, sourceOfFileSidecar } from "./sidecars.ts";

/**
 * In sidecars, file path keys link to the file and comment ids link to the start of the comment in the source, so
 * Ctrl+click moves between a comment and its code. The selector is by file name, so it works in YAML language mode too.
 */
export function registerSidecarLinks(out: vscode.OutputChannel): vscode.Disposable {
  const selector: vscode.DocumentSelector = [
    { scheme: "file", pattern: "**/.dc.yaml" },
    { scheme: "file", pattern: "**/.*.dc.yaml" },
  ];
  return vscode.Disposable.from(
    vscode.languages.registerDocumentLinkProvider(selector, {
      provideDocumentLinks(doc) {
        const sidecar = doc.uri.fsPath;
        const dir = isDirSidecar(sidecar);
        const own = dir ? undefined : sourceOfFileSidecar(sidecar);
        if (!dir && !own) return [];
        return scanSidecarKeys(doc.getText().split(/\r?\n/), dir ? "dir" : "file").flatMap((k) => {
          const range = new vscode.Range(k.line, k.start, k.line, k.end);
          const source = own ?? path.resolve(path.dirname(sidecar), k.role === "file" ? k.text : (k.file ?? ""));
          if (k.role === "file") {
            const link = new vscode.DocumentLink(range, vscode.Uri.file(source));
            link.tooltip = "Open this file";
            return [link];
          }
          const args = encodeURIComponent(JSON.stringify([source, k.text]));
          const link = new vscode.DocumentLink(range, vscode.Uri.parse(`command:dc.openSource?${args}`));
          link.tooltip = `Go to the start of comment ${k.text} in the code`;
          return [link];
        });
      },
    }),
    vscode.commands.registerCommand("dc.openSource", (file?: unknown, id?: unknown) => {
      if (typeof file === "string" && typeof id === "string") return openSource(file, id, out);
    }),
  );
}

/** Opens `file` at the opening (or point) tag of `id`. */
async function openSource(file: string, id: string, out: vscode.OutputChannel): Promise<void> {
  try {
    const doc = await vscode.workspace.openTextDocument(vscode.Uri.file(file));
    const tag = findAnchorTags(doc.getText().split(/\r?\n/), delimitersFor(doc.languageId)).find((t) => t.id === id && !t.closing);
    const pos = new vscode.Position(tag?.line ?? 0, tag?.start ?? 0);
    // A normal tab, so Go Back returns to the sidecar.
    await vscode.window.showTextDocument(doc, { selection: new vscode.Range(pos, pos), preview: false });
    if (!tag) void vscode.window.showInformationMessage(`Found no anchor for ${id} in ${path.basename(file)}.`);
  } catch (e) {
    out.appendLine(`Cannot open ${file}: ${e instanceof Error ? e.message : String(e)}`);
    void vscode.window.showErrorMessage(`Cannot open ${path.basename(file)}.`);
  }
}
