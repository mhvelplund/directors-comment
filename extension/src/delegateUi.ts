// Offers to download a language delegate that dc reported missing. The decisions and the download itself are in
// delegates.ts; this file only asks, shows progress and reports.
import * as fs from "node:fs/promises";
import * as vscode from "vscode";
import type { DelegateInfo } from "./dc.ts";
import { download, isDevVersion, manualInstall, problemWith, pruneOldVersions, storageDir } from "./delegates.ts";

export interface InstallContext {
  context: vscode.ExtensionContext;
  out: vscode.OutputChannel;
  /** After an install: drop cached answers, relint and refresh the panel. */
  installed: () => void;
}

const installing = new Set<string>();

/**
 * The user asked for the download (panel link or command). Nothing offers it unasked: the panel says why a file's
 * comments are not read and links here.
 */
export async function installNow(info: DelegateInfo, ctx: InstallContext): Promise<void> {
  const problem = problemWith(info);
  if (isDevVersion(info.version) || problem) {
    void vscode.window.showInformationMessage(
      problem ? `Not downloading ${info.name}: ${problem}` : `This dc is a development build with no release to download ${info.name} from: build it and put it on ${info.broken ? "DC_DELEGATE_DIR" : "DC_DELEGATE_DIR or PATH"}.`,
    );
    return;
  }
  const key = `${info.name}@${info.version}`;
  if (installing.has(key)) return void vscode.window.showInformationMessage(`${info.name} is already downloading.`);
  installing.add(key);
  try {
    await install(info, ctx);
  } finally {
    installing.delete(key);
  }
}

async function install(info: DelegateInfo, ctx: InstallContext): Promise<void> {
  const dir = storageDir(ctx.context.globalStorageUri.fsPath, info.version);
  try {
    const file = await vscode.window.withProgress(
      { location: vscode.ProgressLocation.Notification, title: `Downloading ${info.name} v${info.version}` },
      () => download(info, dir, fetch, fs),
    );
    ctx.out.appendLine(`Installed ${file}`);
    try {
      for (const gone of await pruneOldVersions(ctx.context.globalStorageUri.fsPath, info, fs)) ctx.out.appendLine(`Removed ${gone}`);
    } catch (e) {
      ctx.out.appendLine(`Could not remove older versions: ${e instanceof Error ? e.message : String(e)}`);
    }
    ctx.installed();
  } catch (e) {
    const reason = e instanceof Error ? e.message : String(e);
    ctx.out.appendLine(`Could not download ${info.name}: ${reason}`);
    // The manual command always works.
    void vscode.window.showErrorMessage(`Could not download ${info.name}: ${reason}. To install it by hand, run: ${manualInstall(info)}`);
  }
}
