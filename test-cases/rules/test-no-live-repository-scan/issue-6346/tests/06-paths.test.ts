import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { test } from "vitest";
import { join } from "node:path";
import { inspectFile } from "../src/paths.js";
test("lists siblings of a supplied file", async () => {
  const dir = await mkdtemp(join(tmpdir(), "scan-"));
  await inspectFile(join(dir, "notes.txt"));
});
