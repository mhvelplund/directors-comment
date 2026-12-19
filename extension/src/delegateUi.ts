// Offers to download a language delegate that dc reported missing. The decisions and the download itself are in
// delegates.ts; this file only asks, shows progress and reports.
import * as fs from "node:fs/promises";
import * as vscode from "vscode";
import type { DelegateInfo } from "./dc.ts";
import { download, isDevVersion, manualInstall, problemWith, PromptState, storageDir } from "./delegates.ts";

/** globalState key: languages the user said "Don't ask again" for. */
export const NEVER_KEY = "dc.delegates.never";

export interface OfferContext {
  context: vscode.ExtensionContext;
  prompts: PromptState;
  out: vscode.OutputChannel;
  /** After an install: drop cached answers, relint and refresh the panel. */
  installed: () => void;
}

export function promptState(context: vscode.ExtensionContext): PromptState {
  return new PromptState(
    () => context.globalState.get<string[]>(NEVER_KEY, []),
    (v) => void context.globalState.update(NEVER_KEY, v),
  );
}

/** Asks once per language and session (lint and show both report the same delegate); never two prompts at once. */
export async function offer(info: DelegateInfo, ctx: OfferContext): Promise<void> {
  const language = info.language;
  if (!ctx.prompts.claim(language)) return;
  try {
    const dev = isDevVersion(info.version);
    const problem = problemWith(info);
    if (problem && !dev) {
      ctx.out.appendLine(`Not offering to download ${info.name}: ${problem}`);
      ctx.prompts.declined(language);
      return;
    }
    const notNow = "Not now";
    const never = "Don't ask again";
    if (dev) {
      const pick = await vscode.window.showInformationMessage(
        `Comments in ${language} files need ${info.name}. This dc is a development build with no release to download ` +
          `from: build ${info.name} and put it in a directory on DC_DELEGATE_DIR or PATH.`,
        notNow,
        never,
      );
      if (pick === never) ctx.prompts.never(language);
      else ctx.prompts.declined(language);
      return;
    }
    const get = "Download";
    const pick = await vscode.window.showInformationMessage(
      `Comments in ${language} files need ${info.name}. Download it from release v${info.version}?`,
      get,
      notNow,
      never,
    );
    if (pick === get) await install(info, ctx);
    else if (pick === never) ctx.prompts.never(language);
    else ctx.prompts.declined(language); // "Not now", or the notification was dismissed
  } finally {
    ctx.prompts.release(language);
  }
}

async function install(info: DelegateInfo, ctx: OfferContext): Promise<void> {
  const dir = storageDir(ctx.context.globalStorageUri.fsPath, info.version);
  try {
    const file = await vscode.window.withProgress(
      { location: vscode.ProgressLocation.Notification, title: `Downloading ${info.name} v${info.version}` },
      () => download(info, dir, fetch, fs),
    );
    ctx.out.appendLine(`Installed ${file}`);
    ctx.installed();
  } catch (e) {
    const reason = e instanceof Error ? e.message : String(e);
    ctx.out.appendLine(`Could not download ${info.name}: ${reason}`);
    // A failed download is not retried by itself in this session; the manual command always works.
    ctx.prompts.declined(info.language);
    void vscode.window.showErrorMessage(`Could not download ${info.name}: ${reason}. To install it by hand, run: ${manualInstall(info)}`);
  }
}
