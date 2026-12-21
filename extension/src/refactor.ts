// Where a comment can move to, and which comment the cursor of a sidecar is on. Pure, so it is tested directly.
import * as path from "node:path";
import { scanSidecarKeys, type SidecarKind } from "./sidecars.ts";

export interface ChainIo {
  exists(p: string): boolean;
  /** True when the existing sidecar at `p` marks the top of the search (`root: true`). */
  isRoot(p: string): boolean;
}

export interface ChainLevel {
  path: string;
  kind: SidecarKind;
}

/** True when the text of a `.dc.yaml` has a metadata document with `root: true`. */
export function isRootText(text: string): boolean {
  const lines = text.split(/\r?\n/);
  const sep = lines.findIndex((l) => /^---\s*$/.test(l));
  return sep >= 0 && lines.slice(0, sep).some((l) => /^root:\s*true\s*(#.*)?$/.test(l));
}

/**
 * The sidecars a comment of `file` can live in, from the file's own sidecar (index 0) up through each directory's `.dc.yaml`.
 * The chain ends at the first sidecar marked `root: true`, a directory holding `.git` (when `gitRoot`), or `workspaceDir`.
 */
export function sidecarChain(file: string, io: ChainIo, gitRoot: boolean, workspaceDir: string): ChainLevel[] {
  const out: ChainLevel[] = [{ path: path.join(path.dirname(file), `.${path.basename(file)}.dc.yaml`), kind: "file" }];
  let dir = path.dirname(file);
  for (;;) {
    const candidate = path.join(dir, ".dc.yaml");
    out.push({ path: candidate, kind: "dir" });
    if (io.exists(candidate) && io.isRoot(candidate)) break;
    if (gitRoot && io.exists(path.join(dir, ".git"))) break;
    if (path.resolve(dir) === path.resolve(workspaceDir)) break;
    const parent = path.dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
  return out;
}

/** The level one step up (towards the root) or down (towards the file) from `current`; undefined at the end of the chain. */
export function moveTarget(chain: ChainLevel[], current: string, direction: "up" | "down"): ChainLevel | undefined {
  const at = chain.findIndex((l) => path.resolve(l.path) === path.resolve(current));
  if (at < 0) return undefined;
  return chain[direction === "up" ? at + 1 : at - 1];
}

export interface EntryAt {
  id: string;
  /** For a per-directory sidecar, the file key the id sits under. */
  file?: string;
}

/** The comment entry the cursor line is in: the last key at or above it, when that is an id. */
export function entryAt(lines: string[], kind: SidecarKind, line: number): EntryAt | undefined {
  const keys = scanSidecarKeys(lines, kind).filter((k) => k.line <= line);
  const last = keys[keys.length - 1];
  return last && last.role === "id" ? { id: last.text, file: last.file } : undefined;
}
