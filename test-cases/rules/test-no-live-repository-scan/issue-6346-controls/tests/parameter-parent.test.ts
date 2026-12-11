import { fileURLToPath, pathToFileURL } from "node:url";
import { mkdtemp, readdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "vitest";

function listJoined(root: string, suffix: string) {
  return readdir(join(root, suffix, ".."));
}

function listParent(file: string) {
  return readdir(dirname(file));
}

test("a suffix can escape before the parent lookup", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await listJoined(join(root, "nested"), "..");
});

test("a backslash does not add a path component on POSIX", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await listParent(join(root, "a\\b/.."));
});

function listUrlParent(file: string) {
  return readdir(dirname(file));
}

test("a relative URL can replace the temporary directory component", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  const file = new URL("scan.txt", pathToFileURL(root));
  await listUrlParent(fileURLToPath(file));
});
