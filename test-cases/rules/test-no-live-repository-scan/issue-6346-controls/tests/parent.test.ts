import { test } from "vitest";
import { mkdtemp, readdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { listParent } from "../src/parent.js";
import { listViaPosixParent } from "../src/posix-parent.js";
test("walks above an owned root", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await listParent(root);
});

const dirname = (_file: string) => process.cwd();
function listWithLocalDirname(file: string) {
  return readdir(dirname(file));
}
test("reports through a same-named helper", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await listWithLocalDirname(join(root, "notes.txt"));
});

test("the POSIX helper cannot prove a native join stays bounded", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await listViaPosixParent(join(root, "notes.txt"));
});
