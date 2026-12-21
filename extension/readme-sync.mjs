// The Features section of the root README is also the Marketplace page. It is the text between the two marker comments;
// build.mjs copies it into this package's README.md, and test/readme.test.ts checks that the two agree.
import { readFileSync, writeFileSync } from "node:fs";

const BLOCK = /<!-- features:start[^>]*-->[\s\S]*?<!-- features:end -->/;

/** The marked Features section of a README, markers included; throws when there is none. */
export function featuresBlock(text) {
  const m = BLOCK.exec(text);
  if (!m) throw new Error("no <!-- features:start --> ... <!-- features:end --> block");
  return m[0];
}

/** Replaces the Features block of `target` with the one of `source`; returns true when the file changed. */
export function syncFeatures(sourcePath, targetPath) {
  const block = featuresBlock(readFileSync(sourcePath, "utf8"));
  const target = readFileSync(targetPath, "utf8");
  featuresBlock(target);
  const next = target.replace(BLOCK, () => block);
  if (next === target) return false;
  writeFileSync(targetPath, next);
  return true;
}
