import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";
import { scan } from "@thistle/sprig";
test("default", () => {
  const root = mkdtempSync(join(tmpdir(), "sprig-"));
  expect(scan(root, {})).toEqual([]);
});
