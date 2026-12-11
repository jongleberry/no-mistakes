import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { beforeEach, test } from "vitest";
import { readSiblingEntries } from "../src/paths.js";
let owned: string;
beforeEach(() => {
  owned = mkdtempSync(join(tmpdir(), "hook-"));
});
test("reads the surrounding directory", () => readSiblingEntries(join(owned, "item.json")));
