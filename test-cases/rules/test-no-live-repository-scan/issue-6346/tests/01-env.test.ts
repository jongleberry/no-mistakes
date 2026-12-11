import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { list } from "../src/environment.js";
test("lists records", async () => {
  const dir = await mkdtemp(join(tmpdir(), "scan-"));
  process.env.RECORDS_ROOT = dir;
  await list();
});
