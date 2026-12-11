import { test } from "vitest";
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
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
