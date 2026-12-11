import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { totalMatches } from "../src/workspace.js";
test("counts local manifests", () => {
  const checkout = mkdtempSync(join(tmpdir(), "checkout-"));
  totalMatches(checkout, "manifests/*.json");
});
