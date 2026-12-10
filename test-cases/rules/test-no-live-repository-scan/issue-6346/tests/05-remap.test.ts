import { tmpdir } from "node:os";
import { test, vi } from "vitest";
import * as fs from "node:fs/promises";
import { join } from "node:path";
test("remaps the canonical directory", async () => {
  const root = await fs.mkdtemp(join(tmpdir(), "scan-"));
  const canonical = join(process.cwd(), "records");
  const originalReaddir = fs.readdir;
  vi.spyOn(fs, "readdir").mockImplementation((...args) => {
    if (args[0] === canonical) args[0] = root;
    return originalReaddir(...args);
  });
});
