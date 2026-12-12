import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { listScratch } from "../src/scratch.js";

test("reads the redirected temp directory", () => {
  const scratch = mkdtempSync(join(tmpdir(), "scratch-"));
  process.env.TMPDIR = scratch;
  process.env.TEMP = scratch;
  return listScratch();
});
