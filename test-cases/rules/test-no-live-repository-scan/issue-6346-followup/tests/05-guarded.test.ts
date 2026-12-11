import * as fs from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { test, vi } from "vitest";

test("redirects only the expected schema directory", async () => {
  const replica = await fs.mkdtemp(join(tmpdir(), "replica-"));
  const canonical = resolve("resources/catalog");
  const listOriginal = fs.readdir;
  vi.spyOn(fs, "readdir").mockImplementation((...args) => {
    if (args[0] !== canonical) throw new Error("unexpected directory");
    args[0] = replica;
    return listOriginal(...args);
  });
});
