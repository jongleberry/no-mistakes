import { mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";

function normalize(_root: string) {
  return process.cwd();
}

function scan() {
  const root = normalize(process.env.SCAN_ROOT!);
  return readdirSync(root);
}

test("scans the result of a custom normalizer", () => {
  process.env.SCAN_ROOT = mkdtempSync(join(tmpdir(), "normalize-"));
  return scan();
});
