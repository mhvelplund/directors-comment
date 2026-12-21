// Offers to install the agent skill, once, and exposes the install as a command. The work itself is in skill.ts.
import * as vscode from "vscode";
import { installSkill, isInstalled } from "./skill.ts";

const DISMISSED_KEY = "dc.skillPromptDismissed";

/** Runs the install with a progress notification and reports the outcome. Never throws. */
export async function installWithProgress(out: vscode.OutputChannel): Promise<boolean> {
  const result = await vscode.window.withProgress(
    { location: vscode.ProgressLocation.Notification, title: "Installing the Director's Comments agent skill" },
    () => installSkill(),
  );
  if (result.output) out.appendLine(result.output);
  if (result.ok) {
    void vscode.window.showInformationMessage("Director's Comments agent skill installed. Restart your agent to load it.");
    return true;
  }
  out.appendLine(result.message);
  const pick = await vscode.window.showErrorMessage(`Could not install the agent skill. ${result.message}`, "Show Output");
  if (pick) out.show();
  return false;
}

/** Asks once per machine (until dismissed for good) whether to install the skill. A no-op once it is installed. */
export async function offerSkill(ctx: vscode.ExtensionContext, out: vscode.OutputChannel): Promise<void> {
  if (!vscode.workspace.getConfiguration("dc").get<boolean>("skill.promptOnStartup", true)) return;
  if (ctx.globalState.get<boolean>(DISMISSED_KEY) || isInstalled()) return;
  const install = "Install";
  const never = "Don't ask again";
  const pick = await vscode.window.showInformationMessage(
    "Install the Director's Comments agent skills, so AI agents read and keep your comments and record their decisions?",
    install,
    "Not now",
    never,
  );
  if (pick === install) await installWithProgress(out);
  else if (pick === never) await ctx.globalState.update(DISMISSED_KEY, true);
}
