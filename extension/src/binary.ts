// Which dc executable the extension runs. Kept free of `vscode` imports so it can be tested directly.
import * as fs from "node:fs";
import * as path from "node:path";

export const DEFAULT_DC_PATH = "dc";

/** The file name of the dc binary bundled into a platform VSIX (see .github/workflows/release.yml). */
export function bundledName(platform: NodeJS.Platform = process.platform): string {
  return platform === "win32" ? "dc.exe" : "dc";
}

/**
 * Resolution order: the `dc.path` setting when the user changed it, then the binary bundled in the extension
 * (`bin/dc`), then `dc` on PATH. `exists` is injectable for tests.
 */
export function resolveDcPath(
  configured: string | undefined,
  extensionPath: string,
  exists: (p: string) => boolean = fs.existsSync,
  platform: NodeJS.Platform = process.platform,
): string {
  const setting = configured?.trim();
  if (setting && setting !== DEFAULT_DC_PATH) return setting;
  const bundled = path.join(extensionPath, "bin", bundledName(platform));
  return exists(bundled) ? bundled : DEFAULT_DC_PATH;
}

/** A VSIX may not keep the executable bit of the bundled binary, so set it before the first run. Failures are harmless. */
export function ensureExecutable(file: string, platform: NodeJS.Platform = process.platform): void {
  if (platform === "win32") return;
  try {
    fs.chmodSync(file, 0o755);
  } catch {
    // Read-only install location or no such file: dc then fails with its own error.
  }
}
