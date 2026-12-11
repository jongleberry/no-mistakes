import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { zipDir } from "../src/archive.js";
test("lists entries to archive", async () => {
  const sourceDir = await mkdtemp(join(tmpdir(), "scan-"));
  await zipDir(sourceDir);
});
