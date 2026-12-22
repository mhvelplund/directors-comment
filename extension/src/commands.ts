import { existsSync, readFileSync } from "node:fs";
import * as path from "node:path";
import * as vscode from "vscode";
import { applyInsertions, applyRemovals, delimitersFor, findAnchorTags, generateId, ID_PATTERN, planInsertion, planRemoval, renameAnchors } from "./anchors.ts";
import * as dc from "./dc.ts";
import { report, type Service } from "./service.ts";
import { entryAt, isRootText, moveTarget, sidecarChain, type ChainLevel } from "./refactor.ts";
import { addEntry, chooseSidecar, findKeyLine, hasEntry, isDirSidecar, putEntry, relPathFor, removeEntry, renameEntry, scanSidecarKeys, sourceOfFileSidecar, takeEntry } from "./sidecars.ts";

export function registerCommands(svc: Service, out: vscode.OutputChannel): vscode.Disposable {
  const edit = () => editComment(svc, out);
  const create = () => createComment(svc, out);
  return vscode.Disposable.from(
    vscode.commands.registerCommand("dc.editComment", edit),
    vscode.commands.registerCommand("dc.createComment", create),
    vscode.commands.registerCommand("dc.deleteComment", () => deleteComment(svc, out)),
    vscode.commands.registerCommand("dc.renameComment", () => renameComment(svc, out)),
    vscode.commands.registerCommand("dc.moveCommentUp", () => moveComment(svc, out, "up")),
    vscode.commands.registerCommand("dc.moveCommentDown", () => moveComment(svc, out, "down")),
    // The older command ids stay, so keybindings made for them keep working.
    vscode.commands.registerCommand("dc.goToComment", edit),
    vscode.commands.registerCommand("dc.insertAnchor", create),
    // The right-click menu shows one of these, by whether text is selected, so its label says what will happen.
    // The panel's sidecar button passes the id of the comment to open.
    vscode.commands.registerCommand("dc.openComment", (id?: unknown) => editComment(svc, out, typeof id === "string" ? id : undefined)),
    // The target of an anchor link in the source: the document, the 0-based line of the tag and the comment id.
    vscode.commands.registerCommand("dc.openAnchor", async (uri?: unknown, line?: unknown, id?: unknown) => {
      if (typeof uri !== "string" || typeof line !== "number" || typeof id !== "string") return;
      const doc = await vscode.workspace.openTextDocument(vscode.Uri.parse(uri));
      await editComment(svc, out, id, { doc, line });
    }),
    vscode.commands.registerCommand("dc.createCommentFromSelection", create),
    vscode.commands.registerCommand("dc.createCommentHere", create),
  );
}

/** The active source editor, or a message saying there is none. */
function sourceEditor(svc: Service): vscode.TextEditor | undefined {
  const ed = vscode.window.activeTextEditor;
  if (ed && svc.supports(ed.document)) return ed;
  void vscode.window.showInformationMessage("No source file is active.");
  return undefined;
}

/** The comment covering the cursor to act on; asks which when several cover it. */
async function pickComment(svc: Service, ed: vscode.TextEditor, placeHolder: string, id?: string): Promise<dc.Comment | undefined> {
  return pickAt(svc, ed.document, ed.selection.active.line, placeHolder, id);
}

/** Like pickComment for a 0-based line of any document, such as the line of an anchor link that was clicked. */
async function pickAt(svc: Service, doc: vscode.TextDocument, line: number, placeHolder: string, id?: string): Promise<dc.Comment | undefined> {
  const r = await svc.showAt(doc, line + 1);
  const named = id === undefined ? undefined : r.comments.find((c) => c.id === id);
  if (named) return named;
  if (r.comments.length === 0) return void vscode.window.showInformationMessage("No director's comment covers this line.");
  if (r.comments.length === 1) return r.comments[0];
  const chosen = await vscode.window.showQuickPick(
    r.comments.map((c) => ({
      label: c.id,
      description: `${c.kind}, lines ${c.startLine}\u2013${c.endLine}`,
      detail: c.summary ?? "No comment in any sidecar",
      c,
    })),
    { placeHolder },
  );
  return chosen?.c;
}

function wholeDocument(doc: vscode.TextDocument): vscode.Range {
  return new vscode.Range(doc.positionAt(0), doc.positionAt(doc.getText().length));
}

/**
 * Opens the sidecar entry of a comment covering the cursor (the one named `id` when given, as from the panel button);
 * offers to create an empty one when the anchor has none yet.
 */
async function editComment(svc: Service, out: vscode.OutputChannel, id?: string, at?: { doc: vscode.TextDocument; line: number }): Promise<void> {
  const ed = at ? undefined : sourceEditor(svc);
  const doc0 = at?.doc ?? ed?.document;
  if (!doc0) return;
  // Opening a sidecar can take a moment (dc, then VS Code and the YAML language server), so say so in the status bar.
  const title = "Director's Comments: opening comment\u2026";
  await vscode.window.withProgress({ location: vscode.ProgressLocation.Window, title }, async () => {
    try {
      const t0 = Date.now();
      const pick = at ? await pickAt(svc, at.doc, at.line, "Edit which comment?", id) : await pickComment(svc, ed!, "Edit which comment?", id);
      if (!pick) return;
      const file = doc0.uri.fsPath;
      if (!pick.source) {
        const answer = await vscode.window.showInformationMessage(`Anchor ${pick.id} has no comment in any sidecar yet.`, "Create It");
        if (answer) await addStub(svc, doc0, pick.id);
        return;
      }
      const t1 = Date.now();
      const sidecar = path.resolve(svc.cwdFor(doc0), pick.source);
      const doc = await vscode.workspace.openTextDocument(vscode.Uri.file(sidecar));
      const t2 = Date.now();
      const rel = isDirSidecar(sidecar) ? relPathFor(sidecar, file) : undefined;
      const pos = new vscode.Position(findKeyLine(doc.getText().split(/\r?\n/), pick.id, rel), 0);
      // Not a preview tab: a preview would replace the source file's tab when that was one, and "Go Back" could not return.
      await vscode.window.showTextDocument(doc, { selection: new vscode.Range(pos, pos), preview: false });
      out.appendLine(`Go to Comment ${pick.id}: dc ${t1 - t0} ms, read sidecar ${t2 - t1} ms, show ${Date.now() - t2} ms`);
    } catch (e) {
      report(out, e);
    }
  });
}

/**
 * Adds an empty entry for `id` to the sidecar `dc` would pick (see chooseSidecar), as part of `we` when given, and
 * returns where the cursor goes once it is applied. Nothing is written when the id already has an entry.
 */
async function planStub(svc: Service, doc: vscode.TextDocument, id: string, we: vscode.WorkspaceEdit) {
  const file = doc.uri.fsPath;
  const choice = chooseSidecar(file, { exists: existsSync }, svc.options(doc).gitRoot);
  const uri = vscode.Uri.file(choice.path);
  const current = choice.isNew ? "" : (await vscode.workspace.openTextDocument(uri)).getText();
  const add = addEntry(current, choice.kind, id, relPathFor(choice.path, file));
  if (!add.existed) {
    if (choice.isNew) {
      we.createFile(uri, { ignoreIfExists: true });
      we.insert(uri, new vscode.Position(0, 0), add.text);
    } else {
      we.replace(uri, wholeDocument(await vscode.workspace.openTextDocument(uri)), add.text);
    }
  }
  return { uri, position: new vscode.Position(add.line, add.column) };
}

/** Saves a sidecar edited through a WorkspaceEdit (dc reads sidecars from disk) and puts the cursor at `position`. */
async function revealSidecar(uri: vscode.Uri, position: vscode.Position): Promise<void> {
  const doc = await vscode.workspace.openTextDocument(uri);
  await doc.save();
  await vscode.window.showTextDocument(doc, { selection: new vscode.Range(position, position), preview: false });
}

async function addStub(svc: Service, doc: vscode.TextDocument, id: string): Promise<void> {
  const we = new vscode.WorkspaceEdit();
  const { uri, position } = await planStub(svc, doc, id, we);
  await vscode.workspace.applyEdit(we);
  await revealSidecar(uri, position);
}

/**
 * Lints `newText` in place of the buffer and says what is wrong: a problem the new text would add that the buffer does not
 * have, or that dc cannot check the file at all. Undefined means the edit is safe. Errors the file already had do not block.
 */
async function checkEdit(svc: Service, doc: vscode.TextDocument, newText: string, verb: string): Promise<string | undefined> {
  const here = path.resolve(doc.uri.fsPath);
  const errorsOf = (r: dc.LintResult) =>
    r.diagnostics.filter((d) => d.severity === "error" && path.resolve(svc.cwdFor(doc), d.file) === here);
  const current = await dc.lintBuffer(svc.options(doc), svc.cwdFor(doc), doc.uri.fsPath, doc.getText());
  // Without its delegate dc cannot check the file at all, so the edit could not be verified.
  const missing = current.missingDelegates[0];
  if (missing) {
    svc.onMissingDelegate(missing);
    const state = missing.broken ? "replaced" : "installed";
    return `${verb}: dc cannot check this file until ${missing.name} is ${state} (run "Director's Comments: Download Missing Language Delegate").`;
  }
  const failed = current.diagnostics.find((d) => d.code === "delegate-failed" && path.resolve(svc.cwdFor(doc), d.file) === here);
  if (failed) return `${verb}: dc cannot check this file: ${failed.message}`;
  const before = errorsOf(current);
  const after = errorsOf(await dc.lintBuffer(svc.options(doc), svc.cwdFor(doc), doc.uri.fsPath, newText));
  const bad = after.find((d) => !before.some((b) => b.code === d.code && b.message === d.message));
  return bad ? `${verb}: dc lint would report "${bad.message}" (line ${bad.line}).` : undefined;
}

/**
 * Creates a comment: a point anchor at the cursor, or a span around the selected lines, plus an empty entry in the
 * nearest sidecar, which opens for typing. The anchor is checked with dc lint before the editor is touched.
 */
async function createComment(svc: Service, out: vscode.OutputChannel): Promise<void> {
  const ed = sourceEditor(svc);
  if (!ed) return;
  const doc = ed.document;
  const delims = delimitersFor(doc.languageId);
  if (!delims) return void vscode.window.showWarningMessage(`No comment syntax known for ${doc.languageId}; cannot create a comment.`);
  const id = await vscode.window.showInputBox({
    prompt: "Comment id (letters, digits, _ and -)",
    value: generateId(),
    validateInput: (v) => (ID_PATTERN.test(v) ? undefined : "Use only letters, digits, _ and -"),
  });
  if (!id) return;
  const sel = ed.selection;
  const plan = planInsertion(
    doc.getText().split(/\r?\n/),
    { startLine: sel.start.line, endLine: sel.end.line, empty: sel.isEmpty, endsAtLineStart: !sel.isEmpty && sel.end.character === 0 },
    delims,
    id,
  );
  try {
    const problem = await checkEdit(svc, doc, applyInsertions(doc.getText(), plan), "Not created");
    if (problem) return void vscode.window.showErrorMessage(problem);
    const eol = doc.eol === vscode.EndOfLine.CRLF ? "\r\n" : "\n";
    const we = new vscode.WorkspaceEdit();
    for (const ins of plan) {
      if (ins.beforeLine >= doc.lineCount) {
        // Appending after the last line, which has no line break of its own: start a new line first.
        we.insert(doc.uri, doc.lineAt(doc.lineCount - 1).range.end, eol + ins.text);
      } else {
        we.insert(doc.uri, new vscode.Position(ins.beforeLine, 0), ins.text + eol);
      }
    }
    const { uri, position } = await planStub(svc, doc, id, we);
    if (!(await vscode.workspace.applyEdit(we))) return void vscode.window.showErrorMessage("Not created: VS Code refused the edit.");
    await revealSidecar(uri, position);
  } catch (e) {
    report(out, e);
  }
}

/** Deletes a comment covering the cursor: all its anchors in the source and its entry in the sidecar that holds it. */
async function deleteComment(svc: Service, out: vscode.OutputChannel): Promise<void> {
  const ed = sourceEditor(svc);
  if (!ed) return;
  const doc = ed.document;
  try {
    const pick = await pickComment(svc, ed, "Delete which comment?");
    if (!pick) return;
    const version = doc.version;
    const lines = doc.getText().split(/\r?\n/);
    const plan = planRemoval(lines, pick.id, delimitersFor(doc.languageId));
    if (plan.edits.length === 0 || plan.unrecognized.length > 0) {
      const where = plan.unrecognized.length > 0 ? ` (line ${plan.unrecognized.join(", ")})` : "";
      return void vscode.window.showErrorMessage(`Not deleted: cannot remove the anchors of ${pick.id} safely${where}. Remove them by hand.`);
    }
    const detail = pick.source ? `This removes its anchors and its entry in ${pick.source}.` : "This removes its anchors; it has no sidecar entry.";
    const answer = await vscode.window.showWarningMessage(`Delete comment ${pick.id}?`, { modal: true, detail }, "Delete");
    if (!answer) return;
    const problem = await checkEdit(svc, doc, applyRemovals(doc.getText(), plan.edits), "Not deleted");
    if (problem) return void vscode.window.showErrorMessage(problem);

    // The plan is by line number: the buffer must not have changed since it was made.
    if (doc.version !== version) return void vscode.window.showErrorMessage("Not deleted: the file changed meanwhile. Try again.");
    const we = new vscode.WorkspaceEdit();
    const gone = plan.edits.filter((e) => e.text === null).map((e) => e.line).sort((a, b) => a - b);
    for (const e of plan.edits) if (e.text !== null) we.replace(doc.uri, doc.lineAt(e.line).range, e.text);
    // One range per run of adjacent lines, so deletions at the end of the file cannot overlap.
    for (let i = 0; i < gone.length; ) {
      let j = i;
      while (j + 1 < gone.length && gone[j + 1] === gone[j] + 1) j++;
      const first = gone[i];
      const last = gone[j];
      if (last + 1 < doc.lineCount) {
        we.delete(doc.uri, new vscode.Range(first, 0, last + 1, 0));
      } else {
        // The last line has no line break after it: take the one before the run.
        const from = first > 0 ? doc.lineAt(first - 1).range.end : new vscode.Position(0, 0);
        we.delete(doc.uri, new vscode.Range(from, doc.lineAt(last).range.end));
      }
      i = j + 1;
    }
    let sidecarUri: vscode.Uri | undefined;
    let leftover: string | undefined;
    if (pick.source) {
      const sidecar = path.resolve(svc.cwdFor(doc), pick.source);
      sidecarUri = vscode.Uri.file(sidecar);
      const sdoc = await vscode.workspace.openTextDocument(sidecarUri);
      const kind = isDirSidecar(sidecar) ? "dir" : "file";
      const res = removeEntry(sdoc.getText(), kind, pick.id, relPathFor(sidecar, doc.uri.fsPath));
      if (res.removed) {
        we.replace(sidecarUri, wholeDocument(sdoc), res.text);
      } else {
        sidecarUri = undefined;
        leftover = pick.source;
      }
    }
    if (!(await vscode.workspace.applyEdit(we))) return void vscode.window.showErrorMessage("Not deleted: VS Code refused the edit.");
    // dc reads sidecars from disk, so the sidecar is saved; the source stays a normal unsaved edit.
    if (sidecarUri) await (await vscode.workspace.openTextDocument(sidecarUri)).save();
    if (leftover) void vscode.window.showWarningMessage(`Deleted the anchors of ${pick.id}, but could not find its entry in ${leftover}; remove it by hand.`);
    else void vscode.window.showInformationMessage(`Deleted comment ${pick.id}.`);
  } catch (e) {
    report(out, e);
  }
}

/** The comment the cursor of the active sidecar is on, with the source file it belongs to and where it is stored. */
function sidecarEntry(ed: vscode.TextEditor) {
  const sidecar = ed.document.uri.fsPath;
  const kind = isDirSidecar(sidecar) ? "dir" : "file";
  const entry = entryAt(ed.document.getText().split(/\r?\n/), kind, ed.selection.active.line);
  if (!entry) return void vscode.window.showInformationMessage("Put the cursor in a comment of the sidecar first.");
  const source = kind === "file" ? sourceOfFileSidecar(sidecar) : entry.file === undefined ? undefined : path.join(path.dirname(sidecar), entry.file);
  if (!source) return void vscode.window.showInformationMessage("Cannot tell which source file this comment belongs to.");
  return { sidecar, kind: kind as "file" | "dir", id: entry.id, source };
}

/** The sidecars `source` can keep comments in, nearest first; `base` is any path inside the workspace folder. */
function chainFor(svc: Service, source: string, base: vscode.Uri): ChainLevel[] {
  const dir = vscode.workspace.getWorkspaceFolder(base)?.uri.fsPath ?? path.dirname(source);
  const gitRoot = vscode.workspace.getConfiguration("dc").get<boolean>("gitRoot", false);
  const isRoot = (p: string) => {
    try {
      return isRootText(readFileSync(p, "utf8"));
    } catch {
      return false;
    }
  };
  void svc;
  return sidecarChain(source, { exists: existsSync, isRoot }, gitRoot, dir);
}

/** Moves the comment under the cursor of a sidecar one level up (towards the root) or down (towards the file). */
async function moveComment(svc: Service, out: vscode.OutputChannel, direction: "up" | "down"): Promise<void> {
  const ed = vscode.window.activeTextEditor;
  if (!ed || !isSidecarNameOf(ed.document)) return void vscode.window.showInformationMessage("Open a sidecar and put the cursor in a comment to move it.");
  try {
    const here = sidecarEntry(ed);
    if (!here) return;
    const chain = chainFor(svc, here.source, ed.document.uri);
    const target = moveTarget(chain, here.sidecar, direction);
    if (!target) {
      const known = chain.some((l) => path.resolve(l.path) === path.resolve(here.sidecar));
      return void vscode.window.showInformationMessage(
        known ? `${here.id} is already in the ${direction === "up" ? "topmost" : "file's own"} sidecar.` : `${here.sidecar} is not one of the sidecars of ${here.source}.`,
      );
    }
    const took = takeEntry(ed.document.getText(), here.kind, here.id, relPathFor(here.sidecar, here.source));
    if (!took.removed) return void vscode.window.showErrorMessage(`Not moved: cannot find ${here.id} in this sidecar.`);
    const targetUri = vscode.Uri.file(target.path);
    const isNew = !existsSync(target.path);
    const targetDoc = isNew ? undefined : await vscode.workspace.openTextDocument(targetUri);
    const put = putEntry(targetDoc?.getText() ?? "", target.kind, relPathFor(target.path, here.source), took.block);
    if (put.existed) return void vscode.window.showErrorMessage(`Not moved: ${path.basename(target.path)} already has an entry for ${here.id}.`);
    const we = new vscode.WorkspaceEdit();
    we.replace(ed.document.uri, wholeDocument(ed.document), took.text);
    if (targetDoc) {
      we.replace(targetUri, wholeDocument(targetDoc), put.text);
    } else {
      we.createFile(targetUri, { ignoreIfExists: true });
      we.insert(targetUri, new vscode.Position(0, 0), put.text);
    }
    if (!(await vscode.workspace.applyEdit(we))) return void vscode.window.showErrorMessage("Not moved: VS Code refused the edit.");
    await ed.document.save();
    await revealSidecar(targetUri, new vscode.Position(put.line, put.column));
    void vscode.window.showInformationMessage(`Moved ${here.id} ${direction} to ${path.relative(svc.cwdFor(ed.document), target.path)}.`);
  } catch (e) {
    report(out, e);
  }
}

function isSidecarNameOf(doc: vscode.TextDocument): boolean {
  return doc.uri.scheme === "file" && /^\.(?:.+\.)?dc\.yaml$/.test(path.basename(doc.uri.fsPath));
}

/**
 * Renames a comment: its anchors in the source, and its key in the sidecar that holds it. Works from the source (the comment
 * under the cursor) and from a sidecar (the comment the cursor is in). A blank answer makes a new id.
 */
async function renameComment(svc: Service, out: vscode.OutputChannel): Promise<void> {
  const active = vscode.window.activeTextEditor;
  try {
    let id: string;
    let source: string;
    let holder: string | undefined;
    if (active && isSidecarNameOf(active.document)) {
      const here = sidecarEntry(active);
      if (!here) return;
      ({ id, source } = here);
      holder = here.sidecar;
    } else {
      const ed = sourceEditor(svc);
      if (!ed) return;
      const pick = await pickComment(svc, ed, "Rename which comment?");
      if (!pick) return;
      id = pick.id;
      source = ed.document.uri.fsPath;
      holder = pick.source ? path.resolve(svc.cwdFor(ed.document), pick.source) : undefined;
    }
    const answer = await vscode.window.showInputBox({
      prompt: `New id for ${id} (blank makes a new one)`,
      value: id,
      validateInput: (v) => (v === "" || ID_PATTERN.test(v) ? undefined : "Use only letters, digits, _ and -"),
    });
    if (answer === undefined) return;
    const newId = answer === "" ? generateId() : answer;
    if (newId === id) return;

    const plan = await planRename(svc, source, id, newId, holder);
    if (!(await vscode.workspace.applyEdit(plan.we))) return void vscode.window.showErrorMessage("Not renamed: VS Code refused the edit.");
    if (plan.sidecar) await (await vscode.workspace.openTextDocument(plan.sidecar)).save();
    void vscode.window.showInformationMessage(
      plan.sidecar ? `Renamed ${id} to ${newId}.` : `Renamed the anchors of ${id} to ${newId}; no sidecar has an entry for it.`,
    );
  } catch (e) {
    if (e instanceof RenameRefused) void vscode.window.showErrorMessage(e.message);
    else report(out, e);
  }
}

/** A rename dc cannot do safely; the message says why and is shown to the user as it is. */
class RenameRefused extends Error {}

/**
 * The edit that renames comment `id` of `source` to `newId`: its anchors in the source and its key in the sidecar `holder`
 * (found in the file's chain when not given). Throws RenameRefused when the new id is taken or the result would not lint.
 * `sidecar` is the one to save afterwards (dc reads sidecars from disk); undefined when no sidecar has an entry.
 */
async function planRename(svc: Service, source: string, id: string, newId: string, holder?: string): Promise<{ we: vscode.WorkspaceEdit; sidecar?: vscode.Uri }> {
  if (!ID_PATTERN.test(newId)) throw new RenameRefused("Not renamed: use only letters, digits, _ and -.");
  const doc = await vscode.workspace.openTextDocument(vscode.Uri.file(source));
  const lines = doc.getText().split(/\r?\n/);
  if (findAnchorTags(lines, delimitersFor(doc.languageId)).some((t) => t.id === newId)) {
    throw new RenameRefused(`Not renamed: ${newId} is already an anchor in ${path.basename(source)}.`);
  }
  // No sidecar of the file may know the new id either: it would answer for a different anchor.
  const chain = chainFor(svc, source, doc.uri).filter((l) => existsSync(l.path));
  const texts = new Map<string, string>();
  for (const l of chain) texts.set(path.resolve(l.path), (await vscode.workspace.openTextDocument(vscode.Uri.file(l.path))).getText());
  for (const l of chain) {
    if (hasEntry(texts.get(path.resolve(l.path))!, l.kind, newId, relPathFor(l.path, source))) {
      throw new RenameRefused(`Not renamed: ${path.basename(l.path)} already has an entry for ${newId}.`);
    }
  }
  holder ??= chain.find((l) => hasEntry(texts.get(path.resolve(l.path))!, l.kind, id, relPathFor(l.path, source)))?.path;

  const renamed = renameAnchors(lines, id, newId);
  const problem = await checkEdit(svc, doc, renamed.join(doc.eol === vscode.EndOfLine.CRLF ? "\r\n" : "\n"), "Not renamed");
  if (problem) throw new RenameRefused(problem);
  const we = new vscode.WorkspaceEdit();
  renamed.forEach((text, i) => {
    if (text !== lines[i]) we.replace(doc.uri, doc.lineAt(i).range, text);
  });
  let sidecar: vscode.Uri | undefined;
  if (holder) {
    sidecar = vscode.Uri.file(holder);
    const sdoc = await vscode.workspace.openTextDocument(sidecar);
    const res = renameEntry(sdoc.getText(), isDirSidecar(holder) ? "dir" : "file", id, newId, relPathFor(holder, source));
    if (res.renamed) we.replace(sidecar, wholeDocument(sdoc), res.text);
    else sidecar = undefined;
  }
  return { we, sidecar };
}

/**
 * F2 (Rename Symbol) on an anchor tag in source, or on a comment id in a sidecar, renames the comment everywhere: anchors
 * and sidecar key. VS Code applies the returned edit; the sidecar is saved once it shows the change, as dc reads the disk.
 */
export function registerRenameProvider(svc: Service, out: vscode.OutputChannel): vscode.Disposable {
  const toSave = new Set<string>();
  const refused = (e: unknown): never => {
    if (e instanceof RenameRefused) throw new Error(e.message);
    report(out, e);
    throw new Error("Director's Comments could not rename; see the output channel.");
  };
  const provide = async (source: string, id: string, newName: string, holder?: string) => {
    try {
      const plan = await planRename(svc, source, id, newName, holder);
      if (plan.sidecar) toSave.add(plan.sidecar.fsPath);
      return plan.we;
    } catch (e) {
      return refused(e);
    }
  };
  const sidecarSelector: vscode.DocumentSelector = [
    { scheme: "file", pattern: "**/.dc.yaml" },
    { scheme: "file", pattern: "**/.*.dc.yaml" },
  ];
  return vscode.Disposable.from(
    vscode.languages.registerRenameProvider({ scheme: "file" }, {
      prepareRename(doc, pos) {
        if (!svc.supports(doc)) throw new Error("Not a source file.");
        const tag = findAnchorTags(doc.getText().split(/\r?\n/), delimitersFor(doc.languageId)).find((t) => t.line === pos.line && pos.character >= t.start && pos.character <= t.end);
        if (!tag) throw new Error("Put the cursor on a director's comment anchor to rename it.");
        const from = doc.lineAt(tag.line).text.indexOf(tag.id, tag.start + 3);
        return { range: new vscode.Range(tag.line, from, tag.line, from + tag.id.length), placeholder: tag.id };
      },
      provideRenameEdits(doc, pos, newName) {
        const tag = findAnchorTags(doc.getText().split(/\r?\n/), delimitersFor(doc.languageId)).find((t) => t.line === pos.line && pos.character >= t.start && pos.character <= t.end);
        if (!tag) throw new Error("Put the cursor on a director's comment anchor to rename it.");
        return provide(doc.uri.fsPath, tag.id, newName);
      },
    }),
    vscode.languages.registerRenameProvider(sidecarSelector, {
      prepareRename(doc, pos) {
        const here = sidecarKeyAt(doc, pos);
        if (!here) throw new Error("Put the cursor on a comment id to rename it.");
        return { range: new vscode.Range(here.key.line, here.key.start, here.key.line, here.key.end), placeholder: here.key.text };
      },
      provideRenameEdits(doc, pos, newName) {
        const here = sidecarKeyAt(doc, pos);
        if (!here) throw new Error("Put the cursor on a comment id to rename it.");
        return provide(here.source, here.key.text, newName, doc.uri.fsPath);
      },
    }),
    vscode.workspace.onDidChangeTextDocument((e) => {
      if (e.contentChanges.length > 0 && toSave.delete(e.document.uri.fsPath)) void e.document.save();
    }),
  );
}

/** The comment id key at a position of a sidecar, with the source file it belongs to. */
function sidecarKeyAt(doc: vscode.TextDocument, pos: vscode.Position) {
  const sidecar = doc.uri.fsPath;
  const kind = isDirSidecar(sidecar) ? "dir" : "file";
  const key = scanSidecarKeys(doc.getText().split(/\r?\n/), kind).find((k) => k.role === "id" && k.line === pos.line && pos.character >= k.start && pos.character <= k.end);
  if (!key) return undefined;
  const source = kind === "file" ? sourceOfFileSidecar(sidecar) : key.file === undefined ? undefined : path.join(path.dirname(sidecar), key.file);
  return source ? { key, source } : undefined;
}
