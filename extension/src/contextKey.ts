import * as vscode from "vscode";
import * as path from "node:path";
import { debounce } from "./cache.ts";
import { isSidecarName } from "./dc.ts";
import type { Service } from "./service.ts";

/**
 * Keeps two context keys for the right-click menu: `dc.onComment` (a comment covers the cursor line, so Edit and Delete
 * apply) and `dc.isSidecar` (the file is a sidecar, which has no anchors to act on).
 */
export function registerContextKeys(svc: Service): { refresh: () => void } {
  const set = (key: string, value: boolean) => void vscode.commands.executeCommand("setContext", key, value);
  let seq = 0;
  const update = async () => {
    const n = ++seq;
    const ed = vscode.window.activeTextEditor;
    set("dc.isSidecar", !!ed && isSidecarName(path.basename(ed.document.uri.fsPath)));
    let on = false;
    if (ed && svc.supports(ed.document)) {
      try {
        on = (await svc.showAt(ed.document, ed.selection.active.line + 1)).comments.length > 0;
      } catch {
        // dc missing or failing is reported elsewhere (panel, hover); here it only means no menu items.
      }
    }
    if (n === seq) set("dc.onComment", on);
  };
  return { refresh: debounce(() => void update(), () => svc.debounceMs()) };
}
