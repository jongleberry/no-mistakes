import { globSync } from "node:fs";
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";

function list(cwd: string, pattern: string) {
  return globSync(pattern, { cwd });
}

test("a character class can select a parent of the worktree", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  return list(root, "[.][.]/sibling/**");
});
