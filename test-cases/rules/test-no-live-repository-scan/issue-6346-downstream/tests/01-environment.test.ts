import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { listReceipts } from "../src/receipts.js";

test("reads receipts from an owned directory", () => {
  const directory = mkdtempSync(join(tmpdir(), "receipts-"));
  process.env.SYNTHETIC_RECEIPTS = directory;
  return listReceipts();
});
