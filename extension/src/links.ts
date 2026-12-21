import * as vscode from "vscode";
import { delimitersFor, findAnchorTags } from "./anchors.ts";
import type { Service } from "./service.ts";

/** Makes the anchor tags in source comments links: Ctrl+click (Cmd+click) opens the comment's sidecar entry. */
export function registerAnchorLinks(svc: Service): vscode.Disposable {
  return vscode.languages.registerDocumentLinkProvider(
    { scheme: "file" },
    {
      provideDocumentLinks(doc) {
        if (!svc.supports(doc)) return [];
        return findAnchorTags(doc.getText().split(/\r?\n/), delimitersFor(doc.languageId)).map((t) => {
          const args = encodeURIComponent(JSON.stringify([doc.uri.toString(), t.line, t.id]));
          const link = new vscode.DocumentLink(new vscode.Range(t.line, t.start, t.line, t.end), vscode.Uri.parse(`command:dc.openAnchor?${args}`));
          link.tooltip = `Go to director's comment ${t.id}`;
          return link;
        });
      },
    },
  );
}
