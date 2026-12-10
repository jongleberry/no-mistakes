import { mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";

test("the omitted suffix leaves the owned temporary directory", () => {
  const root = mkdtempSync(join(tmpdir(), "scan-"));
  readdirSync(join(root, "a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../a/../.."));
});
