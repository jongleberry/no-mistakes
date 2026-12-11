import { globSync } from "node:fs";
import { join } from "node:path";

function scan(cwd: string, pattern: string) {
  return globSync(pattern, { cwd });
}

function countFiles(cwd: string, pattern: string) {
  return globSync(pattern, { cwd }).length;
}

export function scanThroughJoin(root: string, suffix: string) {
  return countFiles(join(root, suffix), "*.txt");
}

export function scanThroughParameter(root: string) {
  return scan(root, "*.txt");
}

function scanFixture(cwd: string, pattern: string) {
  return globSync(pattern, { cwd });
}

export function scanThroughFixture(root: string) {
  return scanFixture(join(root, "fixtures"), "*.txt");
}
