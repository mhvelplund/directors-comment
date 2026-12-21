// Bundles src/extension.ts into out/extension.cjs, copies the sidecar JSON Schemas and the repository LICENSE next to
// the manifest (vsce looks for the license there; the root file stays the only tracked copy) and copies the root README's
// Features section into README.md.
import { build } from "esbuild";
import { copyFileSync, cpSync, mkdirSync } from "node:fs";
import { syncFeatures } from "./readme-sync.mjs";

mkdirSync("schema", { recursive: true });
cpSync("../schema", "schema", { recursive: true });
copyFileSync("../LICENSE", "LICENSE");
// The Marketplace page (README.md here) carries the Features section of the root README.
syncFeatures("../README.md", "README.md");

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
