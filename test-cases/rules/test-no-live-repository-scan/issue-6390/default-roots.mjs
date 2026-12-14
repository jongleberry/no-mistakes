import { globSync as list, mkdtempSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const local = mkdtempSync(join(tmpdir(), "module-"));
const clean = mkdtempSync(join(tmpdir(), "empty-"));
symlinkSync(process.cwd(), join(local, "live"), "dir");

export function scanDefault(pattern, root = local) {
  return list(pattern, { cwd: root });
}
export function scanClean(pattern, root = clean) {
  return list(pattern, { cwd: root });
}
