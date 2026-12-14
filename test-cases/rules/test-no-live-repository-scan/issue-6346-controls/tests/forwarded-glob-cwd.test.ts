import { test } from "vitest";
import { mkdtemp, symlink } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  scanCanceledGlob,
  scanEscapedGlob,
  scanBangGlob,
  scanNegatedGlob,
  scanLinkedGlob,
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
});

test("interior exclamation marks stay literal in a normalized suffix", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  scanBangGlob(root);
  scanNegatedGlob(root);
});
