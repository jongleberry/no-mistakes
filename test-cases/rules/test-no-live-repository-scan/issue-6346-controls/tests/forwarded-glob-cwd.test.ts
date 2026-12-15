import { test } from "vitest";
import { mkdir, mkdtemp, symlink } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  scanCanceledGlob,
  scanEscapedGlob,
  scanBangGlob,
  scanNegatedGlob,
  scanLinkedGlob,
  scanLinkedWildcardGlob,
  scanNestedJoinedCleanGlob,
  scanNestedJoinedWildcardGlob,
  scanNestedLinkedGlob,
  scanThroughFixture,
  scanThroughJoin,
  scanThroughParameter,
} from "../src/forwarded-glob-cwd.js";

test("a forwarded cwd can climb above its owned root", async () => {
  const parent = await mkdtemp(join(tmpdir(), "scan-parent-"));
  const root = await mkdtemp(join(parent, "scan-child-"));
  scanThroughJoin(root, "..");
});

test("forwarding the root unchanged keeps the scan bounded", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  scanThroughParameter(root);
});

test("a known fixture directory keeps the forwarded scan bounded", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  scanThroughFixture(root);
});

test("normalized and escaping parent steps in a forwarded glob", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  scanCanceledGlob(root);
  scanEscapedGlob(root);
});

test("a normalized suffix still checks links it names", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await symlink(process.cwd(), join(root, "checkout"), "dir");
  scanLinkedGlob(root);
  scanLinkedWildcardGlob(root);
});

test("interior exclamation marks stay literal in a normalized suffix", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  scanBangGlob(root);
  scanNegatedGlob(root);
});

test("nested forwarded suffixes check links in source order", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await mkdir(join(root, "outer"), { recursive: true });
  await symlink(process.cwd(), join(root, "outer", "inner"), "dir");
  await symlink(process.cwd(), join(root, "outer", "checkout"), "dir");
  scanNestedLinkedGlob(root);
  scanNestedJoinedWildcardGlob(root);
  scanNestedJoinedCleanGlob(root);
});
