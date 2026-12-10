import { mkdtemp, readdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";

const dirname = (_file: string) => process.cwd();
function list(file: string) {
  return readdir(dirname(file || join(file, "child")));
}

test("a local dirname can return a live path", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await list(join(root, "notes.txt"));
});
