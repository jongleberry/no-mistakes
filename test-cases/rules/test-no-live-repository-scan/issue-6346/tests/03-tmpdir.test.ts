import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, vi } from "vitest";
import { listTemp } from "../src/os-temp.js";
test("lists the temporary directory", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  vi.stubEnv("TMPDIR", root);
  vi.stubEnv("TEMP", root);
  await listTemp();
});
