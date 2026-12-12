import { mkdirSync, mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";

function listLogs() {
  const logs = join(tmpdir(), "logs");
  return readdirSync(logs);
}

test("reads a child of the redirected temp directory", () => {
  const scratch = mkdtempSync(join(tmpdir(), "logs-"));
  process.env.TMPDIR = scratch;
  process.env.TEMP = scratch;
  mkdirSync(join(scratch, "logs"));
  return listLogs();
});
