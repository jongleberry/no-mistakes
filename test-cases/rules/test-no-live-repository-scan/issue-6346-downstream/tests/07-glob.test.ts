import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { countFiles } from "../src/workspace.js";

test("counts manifests in the worktree", () => {
  const worktree = mkdtempSync(join(tmpdir(), "worktree-"));
  return countFiles(worktree, "**/*.json");
});
