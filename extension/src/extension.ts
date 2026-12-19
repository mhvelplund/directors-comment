import * as vscode from "vscode";
import { registerCommands } from "./commands.ts";
import { offer, promptState } from "./delegateUi.ts";
import { missingDelegateNotice } from "./delegates.ts";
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

  // Language delegates are downloaded on request into global storage, per dc version (see delegateUi.ts).
  const refreshAll = () => {
    svc.invalidate();
    panel.refresh();
    diagnostics.relintAll();
  };
  const prompts = promptState(ctx);
  svc.onMissingDelegate = (info) => {
    // A dc of another release (dc.path) looks in its own version's directory, which may already hold the delegate.
    if (svc.delegateDirs.learn(info.version)) return refreshAll();
    // Declining (or a failed download) turns the quiet wait into a visible notice, so relint once when this offer did
    // that. Only then: a refresh reports the missing delegate again, and must not come back here to refresh again.
    const wasOffering = prompts.shouldOffer(info.language);
    void offer(info, { context: ctx, prompts, out, installed: refreshAll }).then(() => {
      if (wasOffering && !prompts.shouldOffer(info.language)) refreshAll();
    });
  };
  svc.delegateNotice = (info) => missingDelegateNotice(info, prompts.shouldOffer(info.language));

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
    vscode.commands.registerCommand("dc.installSkill", () => installWithProgress(out)),
    vscode.window.registerWebviewViewProvider("dc.panel", panel),
    vscode.window.onDidChangeTextEditorSelection(() => panel.refresh()),
    vscode.window.onDidChangeActiveTextEditor(() => panel.refresh()),
    vscode.workspace.onDidChangeTextDocument(() => panel.refresh()),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration("dc")) {
        svc.invalidate();
        panel.refresh();
        diagnostics.relintAll();
      }
    }),
  );

  void offerSkill(ctx, out);
}

export function deactivate(): void {}
