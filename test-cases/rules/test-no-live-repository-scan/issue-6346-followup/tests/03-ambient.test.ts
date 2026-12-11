import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, vi } from "vitest";
import { listCurrentScratch } from "../src/ambient.js";

test("uses the redirected scratch directory", () => {
  const scratch = mkdtempSync(join(tmpdir(), "ambient-"));
  vi.stubEnv("TMPDIR", scratch);
  vi.stubEnv("TEMP", scratch);
  listCurrentScratch();
});
