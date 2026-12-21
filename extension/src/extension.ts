import * as vscode from "vscode";
import { registerCommands, registerRenameProvider } from "./commands.ts";
import { registerContextKeys } from "./contextKey.ts";
import { registerAnchorLinks } from "./links.ts";
import { registerSidecarLinks } from "./sidecarLinks.ts";
import { installNow } from "./delegateUi.ts";
import { registerDiagnostics } from "./diagnostics.ts";
import { registerHover } from "./hover.ts";
import { PanelProvider } from "./panel.ts";
import { Service } from "./service.ts";
import { installWithProgress, offerSkill } from "./skillPrompt.ts";

export function activate(ctx: vscode.ExtensionContext): void {
  const out = vscode.window.createOutputChannel("Director's Comments");
  const svc = new Service({
    extensionPath: ctx.extensionPath,
    globalStorage: ctx.globalStorageUri.fsPath,
    dcVersion: String((ctx.extension.packageJSON as { dcVersion?: unknown }).dcVersion ?? ""),
  });
  const panel = new PanelProvider(svc, out);
  const diagnostics = registerDiagnostics(svc, out);
  const contextKeys = registerContextKeys(svc, out);

  // Language delegates are downloaded on request into global storage, per dc version (see delegateUi.ts).
  const refreshAll = () => {
    svc.invalidate();
    panel.refresh();
    contextKeys.refresh();
    diagnostics.relintAll();
  };
  svc.onMissingDelegate = (info) => {
    svc.missing.set(info.name, info);
    // A dc of another release (dc.path) looks in its own version's directory, which may already hold the delegate.
    if (svc.delegateDirs.learn(info.version)) refreshAll();
  };

  // Sidecars are read from disk by dc, so a change to one invalidates cached answers for every open file.
  const watcher = vscode.workspace.createFileSystemWatcher("**/*.dc.yaml");
  const sidecarChanged = refreshAll;

  ctx.subscriptions.push(
    out,
    watcher,
    watcher.onDidChange(sidecarChanged),
    watcher.onDidCreate(sidecarChanged),
    watcher.onDidDelete(sidecarChanged),
    diagnostics,
    registerHover(svc, out),
    registerCommands(svc, out),
    registerRenameProvider(svc, out),
    // The panel link passes the delegate's name; from the command palette, pick one when several are missing.
    vscode.commands.registerCommand("dc.installDelegate", async (name?: unknown) => {
      let info = typeof name === "string" ? svc.missing.get(name) : undefined;
      if (!info) {
        const all = [...svc.missing.values()];
        if (all.length === 0) return void vscode.window.showInformationMessage("No language delegate is missing.");
        info = all[0];
        if (all.length > 1) {
          const pick = await vscode.window.showQuickPick(all.map((i) => ({ label: i.name, i })), { placeHolder: "Download which delegate?" });
          if (!pick) return;
          info = pick.i;
        }
      }
      const done = info;
      return installNow(done, {
        context: ctx,
        out,
        installed: () => {
          svc.missing.delete(done.name);
          refreshAll();
        },
      });
    }),
    vscode.commands.registerCommand("dc.installSkill", () => installWithProgress(out)),
    vscode.window.registerWebviewViewProvider("dc.panel", panel),
    registerAnchorLinks(svc),
    registerSidecarLinks(out),
    vscode.window.onDidChangeTextEditorSelection(() => (panel.refresh(), contextKeys.refresh())),
    vscode.window.onDidChangeActiveTextEditor(() => (panel.refresh(), contextKeys.refresh())),
    vscode.workspace.onDidChangeTextDocument(() => (panel.refresh(), contextKeys.refresh())),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration("dc")) {
        svc.invalidate();
        panel.refresh();
        contextKeys.refresh();
        diagnostics.relintAll();
      }
    }),
  );

  void offerSkill(ctx, out);
}

export function deactivate(): void {}
