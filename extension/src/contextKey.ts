import * as vscode from "vscode";
import * as path from "node:path";
import { debounce } from "./cache.ts";
import { isSidecarName } from "./dc.ts";
import type { Service } from "./service.ts";

/**
 * Keeps two context keys for the right-click menu: `dc.onComment` (a comment covers the cursor line, so Edit and Delete
 * apply) and `dc.isSidecar` (the file is a sidecar, which has no anchors to act on).
 */
export function registerContextKeys(svc: Service, out: vscode.OutputChannel): { refresh: () => void } {
  const set = (key: string, value: boolean) => void vscode.commands.executeCommand("setContext", key, value);
  let seq = 0;
  const update = async () => {
    const n = ++seq;
    const ed = vscode.window.activeTextEditor;
    set("dc.isSidecar", !!ed && isSidecarName(path.basename(ed.document.uri.fsPath)));
    let on = false;
    if (ed && svc.supports(ed.document)) {
      try {
        // A comment on the cursor line, or else on the first selected line, makes Go to and Delete apply.
        const lines = [ed.selection.active.line, ed.selection.start.line];
        for (const line of lines) {
          if ((await svc.showAt(ed.document, line + 1)).comments.length > 0) {
            on = true;
            break;
          }
        }
      } catch (e) {
        // dc missing or failing is also reported by the panel and hover; here it only means no menu items.
        out.appendLine(`Right-click menu: cannot tell whether a comment covers the cursor: ${e instanceof Error ? e.message : String(e)}`);
      }
    }
    if (n === seq) set("dc.onComment", on);
  };
  void update();
  return { refresh: debounce(() => void update(), () => svc.debounceMs()) };
}
