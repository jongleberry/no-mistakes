import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { visit } from "../src/fn.mts";

const root = mkdtempSync(join(tmpdir(), "p-"));
try {
  visit(join(root, "rules"));
} finally {
  rmSync(root, { recursive: true });
}
