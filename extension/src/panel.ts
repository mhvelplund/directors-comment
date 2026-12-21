import * as vscode from "vscode";
import { debounce } from "./cache.ts";
import { renderPanel } from "./render.ts";
import { report, type Service } from "./service.ts";

/** The side panel: shows the comments covering the cursor, following it as it moves. */
export class PanelProvider implements vscode.WebviewViewProvider {
  private view?: vscode.WebviewView;
  private seq = 0;
  private svc: Service;
  private out: vscode.OutputChannel;
  readonly refresh: () => void;

  constructor(svc: Service, out: vscode.OutputChannel) {
    this.svc = svc;
    this.out = out;
    this.refresh = debounce(() => void this.update(), () => svc.debounceMs());
  }

  resolveWebviewView(view: vscode.WebviewView): void {
    this.view = view;
    view.webview.options = { enableScripts: false, enableCommandUris: ["dc.installDelegate", "dc.openComment"] };
    view.onDidDispose(() => (this.view = undefined));
    view.onDidChangeVisibility(() => view.visible && void this.update());
    void this.update();
  }

  private async update(): Promise<void> {
    const view = this.view;
    if (!view?.visible) return;
    const ed = vscode.window.activeTextEditor;
    const n = ++this.seq;
    let body: string;
    if (!ed || !this.svc.supports(ed.document)) {
      body = renderPanel(null);
    } else {
      try {
        const r = await this.svc.showAt(ed.document, ed.selection.active.line + 1);
        body = renderPanel(r);
      } catch (e) {
        report(this.out, e);
        body = `<p class="warn">${String((e as Error).message).replace(/&/g, "&amp;").replace(/</g, "&lt;")}</p>`;
      }
    }
    if (n === this.seq && this.view === view) view.webview.html = page(body);
  }
}

function page(body: string): string {
  // No scripts at all; styles use the editor theme variables.
  return `<!DOCTYPE html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline';">
<style>
body { font-family: var(--vscode-font-family); font-size: var(--vscode-font-size); color: var(--vscode-foreground); padding: 0 12px; }
h3 { margin: 12px 0 4px; font-size: 1em; }
section { border-bottom: 1px solid var(--vscode-panel-border); padding-bottom: 8px; }
.meta { color: var(--vscode-descriptionForeground); font-weight: normal; font-size: 0.9em; }
.warn { color: var(--vscode-editorWarning-foreground); }
.missing { color: var(--vscode-descriptionForeground); font-style: italic; }
code, pre { font-family: var(--vscode-editor-font-family); }
pre { overflow-x: auto; background: var(--vscode-textCodeBlock-background); padding: 6px; }
a { color: var(--vscode-textLink-foreground); }
a.button { display: inline-block; padding: 4px 12px; border-radius: 2px; text-decoration: none; background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
a.button:hover { background: var(--vscode-button-hoverBackground); }
a.button:focus-visible { outline: 1px solid var(--vscode-focusBorder); outline-offset: 2px; }
</style></head><body>${body}</body></html>`;
}
