import { test } from "vitest";
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  countFiles,
  globResolvedPattern,
  globWithFixtureCwd,
  globWithJoinedCwd,
  globWithOwnedPattern,
} from "../src/worktree.js";
test("globs outside the supplied worktree", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await countFiles(root, "**/../../*.txt");
});

test("an absolute pattern ignores the fixture cwd", async () => {
  await globWithFixtureCwd("/source/**/*.txt");
});

test("resolving a relative pattern makes it absolute", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await globResolvedPattern("source/**/*.txt", root);
});

test("a dynamic cwd can climb above the owned root", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await globWithJoinedCwd("**/*.txt", root, "..");
});

test("an owned absolute pattern is already bounded", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await globWithOwnedPattern(join(root, "**/*.txt"), root);
});
