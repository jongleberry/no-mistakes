import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { countFiles } from "../src/worktree.js";
test("counts worktree files", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await countFiles(root, "**/*.txt");
});
