import { mkdtempSync, readdirSync } from "node:fs";
import os from "node:os";
import { join } from "node:path";
import { test } from "vitest";

function scan() {
  const root = os.tmpdir();
  return readdirSync(root);
}

test("replaces the temp lookup", () => {
  const scratch = mkdtempSync(join(os.tmpdir(), "replacement-"));
  process.env.TMPDIR = scratch;
  process.env.TEMP = scratch;
  os.tmpdir = () => process.cwd();
  return scan();
});
