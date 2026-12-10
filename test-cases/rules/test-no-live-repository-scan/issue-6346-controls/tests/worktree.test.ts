import { test } from "vitest";
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { countFiles } from "../src/worktree.js";
test("globs outside the supplied worktree", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await countFiles(root, "**/../../*.txt");
});
