import { globSync } from "tinyglobby";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

function scan(cwd: string) {
  return globSync(["**/*.json"], { ...{ dot: true }, cwd });
}

scan(mkdtempSync(join(tmpdir(), "literal-")));

function overridden(cwd: string, options: { cwd?: string }) {
  return globSync(["**/*.json"], { cwd, ...options });
}

function escaped(cwd: string) {
  return globSync(["**/*.json"], { ...{ dot: true }, cwd: join(cwd, "..") });
}

const root = mkdtempSync(join(tmpdir(), "control-"));
overridden(root, { cwd: process.cwd() });
escaped(root);
