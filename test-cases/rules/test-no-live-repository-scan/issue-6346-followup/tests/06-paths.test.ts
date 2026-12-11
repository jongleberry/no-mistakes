import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { readSiblingEntries } from "../src/paths.js";
test("reads siblings under scratch", () => {
  const owned = mkdtempSync(join(tmpdir(), "siblings-"));
  readSiblingEntries(join(owned, "input.ndjson"));
});
