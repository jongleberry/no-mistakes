import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { listReceipts } from "../src/environment.js";

test("reads the receipt workspace", () => {
  const owned = mkdtempSync(join(tmpdir(), "receipts-"));
  process.env.SYNTHETIC_RECEIPTS = owned;
  listReceipts();
});
