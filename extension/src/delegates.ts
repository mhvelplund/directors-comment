// Downloading a missing language delegate from the GitHub release, and remembering which prompts were declined.
// Free of any `vscode` import so it can be tested with fakes; delegateUi.ts holds the editor side.
import { createHash } from "node:crypto";
import type * as fsp from "node:fs/promises";
import * as path from "node:path";
import { DcError, type DelegateInfo } from "./dc.ts";

const INSTALL_BASE = "https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts";
/** Where every release asset lives; a download URL must point below the release of the version it claims. */
const RELEASES_PATH = "/mhvelplund/directors-comment/releases/download/";
/** The longest either download may take, so a stalled connection cannot leave the progress notification up for ever. */
const DOWNLOAD_TIMEOUT_MS = 60_000;

/** The asset itself, and the release's combined checksum file in the same download directory. */
export function assetUrls(info: DelegateInfo): { asset: string; sums: string } {
  return { asset: info.url, sums: new URL("SHA256SUMS", info.url).href };
}

/** The lowercase sha256 for `asset` in a `sha256sum` style file (`<hex>  <name>` or `<hex> *<name>`). */
export function expectedSha256(sums: string, asset: string): string | undefined {
  for (const line of sums.split(/\r?\n/)) {
    const m = /^([0-9a-fA-F]{64}) [ *](.+)$/.exec(line.trimEnd());
    if (m && m[2] === asset) return m[1].toLowerCase();
  }
  return undefined;
}

export function verify(bytes: Uint8Array, expected: string): boolean {
  return createHash("sha256").update(bytes).digest("hex") === expected.toLowerCase();
}

/** Delegates are kept per version, because a delegate is released in lockstep with the dc that wants it. */
export function storageDir(globalStorage: string, version: string): string {
  return path.join(globalStorage, "delegates", version);
}

/**
 * After `info` was installed, removes that delegate from the other version folders under `delegates/`, and the folders
 * left empty. Only release-version folders are visited and only the file named exactly like the delegate is removed.
 * Best effort: a file in use (Windows) or a vanished folder is skipped. Returns the files removed.
 */
export async function pruneOldVersions(
  globalStorage: string,
  info: DelegateInfo,
  fs: Pick<typeof fsp, "readdir" | "rm" | "rmdir">,
): Promise<string[]> {
  const root = path.join(globalStorage, "delegates");
  const removed: string[] = [];
  let versions: string[];
  try {
    versions = await fs.readdir(root);
  } catch {
    return removed;
  }
  for (const version of versions) {
    if (!RELEASE_VERSION.test(version) || version === info.version) continue;
    const dir = path.join(root, version);
    let files: string[] = [];
    try {
      files = await fs.readdir(dir);
    } catch {
      continue; // not a folder, or gone
    }
    for (const name of files.filter((n) => n === info.name || n === `${info.name}.exe`)) {
      try {
        await fs.rm(path.join(dir, name), { force: true });
        removed.push(path.join(dir, name));
      } catch {
        // in use or not ours to remove: leave it
      }
    }
    await fs.rmdir(dir).catch(() => {}); // fails, and is left alone, while other delegates are in it
  }
  return removed;
}

/** `DC_DELEGATE_DIR` for dc: the extension's directories first, then any the user already set. */
export function delegateDirList(ours: string[], existing: string | undefined, delimiter: string): string {
  return [...ours, ...(existing ? [existing] : [])].join(delimiter);
}

const RELEASE_VERSION = /^\d+\.\d+\.\d+$/;

/**
 * The extension's delegate directories. It starts with the one for the dc version the extension bundles; a dc set
 * through `dc.path` may be another release, and the version it reports in a missing-delegate answer is the one that
 * wins, so its directory is added (first) when it is learnt.
 */
export class DelegateDirs {
  private readonly globalStorage: string;
  private readonly versions: string[];

  constructor(globalStorage: string, dcVersion: string) {
    this.globalStorage = globalStorage;
    this.versions = [dcVersion];
  }

  /** True when `version` is a release version not seen before, so a retry may now find an installed delegate. */
  learn(version: string): boolean {
    if (!RELEASE_VERSION.test(version) || this.versions.includes(version)) return false;
    this.versions.unshift(version);
    return true;
  }

  dirs(): string[] {
    return this.versions.map((v) => storageDir(this.globalStorage, v));
  }
}

/** A development build of dc has no release to download from. */
export function isDevVersion(version: string): boolean {
  return version === "" || version.includes("-");
}

/**
 * Why `info` must not be acted on, or undefined when it looks like a real release asset. Every field came from a
 * subprocess's stdout and ends up in a file name, a URL to fetch or a command shown to the user.
 */
export function problemWith(info: DelegateInfo): string | undefined {
  if (!/^[a-z0-9][a-z0-9_]*$/.test(info.language)) return `unexpected delegate language "${info.language}"`;
  if (info.name !== `dc-${info.language}`) return `unexpected delegate name "${info.name}"`;
  if (isDevVersion(info.version)) return `dc ${info.version || "(no version)"} is a development build, which has no release to download from`;
  if (!RELEASE_VERSION.test(info.version)) return `unexpected version "${info.version}"`;
  const a = info.asset;
  if (!a.startsWith(`${info.name}-`) || /[\\/:]/.test(a) || a.includes("..")) return `unexpected asset name "${a}"`;
  let url: URL;
  try {
    url = new URL(info.url);
  } catch {
    return `unexpected download URL "${info.url}"`;
  }
  if (
    !info.url.startsWith("https://github.com/") ||
    url.protocol !== "https:" ||
    url.host !== "github.com" ||
    url.username !== "" ||
    url.password !== "" ||
    !url.pathname.startsWith(`${RELEASES_PATH}v${info.version}/`) ||
    !url.pathname.endsWith(`/${a}`)
  ) {
    return `unexpected download URL "${info.url}"`;
  }
  return undefined;
}

/** The command that installs the delegate by hand, for when the download is not possible. */
export function manualInstall(info: DelegateInfo, platform: NodeJS.Platform = process.platform): string {
  return platform === "win32"
    ? `& ([scriptblock]::Create((irm ${INSTALL_BASE}/install.ps1))) -Version v${info.version} -Delegate ${info.language}`
    : `curl -fsSL ${INSTALL_BASE}/install.sh | sh -s -- v${info.version} ${info.language}`;
}

/** Why a file's comments are not read, so it does not look like a file without comments. */
export function missingDelegateNotice(info: DelegateInfo, platform: NodeJS.Platform = process.platform): string {
  const dev = isDevVersion(info.version);
  // The fields come from a subprocess: only checked ones are echoed, and only checked ones end up in a command.
  if (problemWith(info) && !(dev && /^[a-z0-9][a-z0-9_]*$/.test(info.language) && info.name === `dc-${info.language}`)) {
    return `Comments in this file are not read: its language delegate ${info.broken ? "could not be started" : "is not installed"}.`;
  }
  const problem = info.broken ? `the ${info.name} found on PATH could not be started` : `${info.name} is not installed`;
  const head = `Comments in ${info.language} files are not read: ${problem}.`;
  // A PATH entry would be found before a development build added after it, so only DC_DELEGATE_DIR helps a broken one.
  const where = info.broken ? "DC_DELEGATE_DIR" : "DC_DELEGATE_DIR or PATH";
  const said = info.broken ? ` dc said: ${info.reason ?? "nothing"}` : "";
  if (dev) return `${head} This dc is a development build: build ${info.name} and put it in a directory on ${where}.${said}`;
  // The install script's directory may come after the broken one on PATH; the extension's own download never does.
  if (info.broken) return `${head} To replace it, run "Download Missing Language Delegate".${said}`;
  return `${head} To install it, run: ${manualInstall(info, platform)}`;
}

async function fetchBytes(fetcher: typeof fetch, url: string): Promise<Uint8Array> {
  let res: Response;
  try {
    res = await fetcher(url, { signal: AbortSignal.timeout(DOWNLOAD_TIMEOUT_MS) });
  } catch (e) {
    throw new DcError("failed", `cannot download ${url}: ${e instanceof Error ? e.message : String(e)}`);
  }
  if (!res.ok) throw new DcError("failed", `cannot download ${url}: HTTP ${res.status} ${res.statusText}`.trimEnd());
  try {
    return new Uint8Array(await res.arrayBuffer());
  } catch (e) {
    throw new DcError("failed", `cannot download ${url}: ${e instanceof Error ? e.message : String(e)}`);
  }
}

/**
 * Fetches the delegate and `SHA256SUMS`, checks the sha256 and installs it as `dir/dc-<language>[.exe]` (without the
 * target suffix, which is the name dc looks for), executable. Nothing is written unless the checksum matches, and the
 * file is written beside the target and renamed into place, so dc never finds a half-written delegate.
 */
export async function download(
  info: DelegateInfo,
  dir: string,
  fetcher: typeof fetch,
  fs: Pick<typeof fsp, "mkdir" | "writeFile" | "rm" | "chmod" | "rename">,
): Promise<string> {
  const problem = problemWith(info);
  if (problem) throw new DcError("failed", problem);
  const urls = assetUrls(info);
  const [bytes, sums] = await Promise.all([fetchBytes(fetcher, urls.asset), fetchBytes(fetcher, urls.sums)]);
  const target = path.join(dir, info.asset.endsWith(".exe") ? `${info.name}.exe` : info.name);
  const expected = expectedSha256(new TextDecoder().decode(sums), info.asset);
  if (!expected) throw new DcError("failed", `${urls.sums} has no checksum for ${info.asset}`);
  if (!verify(bytes, expected)) {
    await fs.rm(target, { force: true });
    throw new DcError("failed", `checksum mismatch for ${info.asset}`);
  }
  const tmp = `${target}.tmp`;
  try {
    await fs.mkdir(dir, { recursive: true });
    await fs.writeFile(tmp, bytes, { mode: 0o755 });
    await fs.chmod(tmp, 0o755);
    await fs.rename(tmp, target);
  } catch (e) {
    await fs.rm(tmp, { force: true }).catch(() => {});
    throw new DcError("failed", `cannot install ${target}: ${e instanceof Error ? e.message : String(e)}`);
  }
  return target;
}
