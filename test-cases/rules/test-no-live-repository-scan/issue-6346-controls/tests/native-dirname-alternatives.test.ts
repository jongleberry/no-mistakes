import { mkdtemp, readdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "vitest";

function list(file: string) {
  return readdir(dirname(file || join(file, "child")));
}

test("Node dirname retains bounded alternatives", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await list(join(root, "notes.txt"));
});
