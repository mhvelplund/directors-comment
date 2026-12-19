// Bundles src/extension.ts into out/extension.cjs and copies the sidecar JSON Schemas and the repository LICENSE next to
// the manifest (vsce looks for the license there; the root file stays the only tracked copy).
import { build } from "esbuild";
import { copyFileSync, cpSync, mkdirSync } from "node:fs";

mkdirSync("schema", { recursive: true });
cpSync("../schema", "schema", { recursive: true });
copyFileSync("../LICENSE", "LICENSE");

await build({
  entryPoints: ["src/extension.ts"],
  bundle: true,
  outfile: "out/extension.cjs",
  platform: "node",
  format: "cjs",
  target: "node20",
  external: ["vscode"],
  sourcemap: true,
  minify: process.argv.includes("--minify"),
});
