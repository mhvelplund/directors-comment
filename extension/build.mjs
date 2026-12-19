// Bundles src/extension.ts into out/extension.js and copies the sidecar JSON Schemas next to the manifest.
import { build } from "esbuild";
import { cpSync, mkdirSync } from "node:fs";

mkdirSync("schema", { recursive: true });
cpSync("../schema", "schema", { recursive: true });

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
