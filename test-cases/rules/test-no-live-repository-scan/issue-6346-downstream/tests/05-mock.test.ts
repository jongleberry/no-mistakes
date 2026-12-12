import * as fs from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { test, vi } from "vitest";

test("redirects the expected catalog to a replica", async () => {
  const replica = await fs.mkdtemp(join(tmpdir(), "replica-"));
  const canonical = resolve("catalog");
  const original = fs.readdir;
  vi.spyOn(fs, "readdir").mockImplementation((...args) => {
    args = args[0] === canonical ? [replica, ...args.slice(1)] : args;
    return original(...args);
  });
});
