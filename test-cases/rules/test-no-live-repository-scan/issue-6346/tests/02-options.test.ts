import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { listLocal } from "../src/options.js";
test("lists a local directory", async () => {
  const dir = await mkdtemp(join(tmpdir(), "scan-"));
  await listLocal({ localDir: dir });
});
