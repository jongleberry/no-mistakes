import { globSync } from "glob";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

function scan(pattern: string) {
  return globSync([pattern]);
}

scan(join(process.cwd(), "fixtures/{../src,local}/*.txt"));

function scanChild(pattern: string) {
  const root = mkdtempSync(join(tmpdir(), "glob-"));
  return globSync([join(root, pattern)]);
}

scanChild("{../src,local}/*.txt");

function scanMixed(pattern: string) {
  const root = mkdtempSync(join(tmpdir(), "glob-"));
  return globSync([join(root, pattern), "src/*.ts"]);
}

scanMixed("{../src,local}/*.txt");
