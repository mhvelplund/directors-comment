import * as vscode from "vscode";
import { renderHover } from "./render.ts";
import { report, type Service } from "./service.ts";

export function registerHover(svc: Service, out: vscode.OutputChannel): vscode.Disposable {
  return vscode.languages.registerHoverProvider(
    { scheme: "file" },
    {
      async provideHover(doc, pos, token) {
        if (!svc.supports(doc)) return undefined;
        try {
          const r = await svc.showAt(doc, pos.line + 1);
          if (token.isCancellationRequested) return undefined;
          const text = renderHover(r);
          if (!text) return undefined;
          // Untrusted: comment text must not run commands or inject HTML.
          const md = new vscode.MarkdownString(text, false);
          md.isTrusted = false;
          md.supportHtml = false;
          return new vscode.Hover(md);
        } catch (e) {
          report(out, e);
          return undefined;
        }
      },
    },
  );
}
