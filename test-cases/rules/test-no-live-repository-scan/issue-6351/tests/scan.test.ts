import { test } from "vitest";
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { glob } from "fast-glob";

function visit(root: string, pattern: string) {
  const base = root;
  return glob(pattern, { cwd: join(base, "nested") });
}
function opaque(root: string, pattern: string) {
  return glob(pattern, { cwd: join(root, process.argv[2]) });
}
function escape(root: string, pattern: string) {
  return glob(pattern, { cwd: join(root, "..") });
}
function chained(root: string, pattern: string) {
  const base = root;
  const copy = base;
  return glob(pattern, { cwd: join(copy, "nested") });
}
function mutated(root: string, pattern: string) {
  let base = root;
  base = join(base, "other");
  return glob(pattern, { cwd: join(base, "nested") });
}
function unmodified(root: string, pattern: string) {
  const base = root;
  return glob(pattern, { cwd: join(base) });
}
function absolute(root: string, pattern: string) {
  return glob(pattern, { cwd: join(root, "nested") });
}
test("nested fixture", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await visit(root, "**/*.txt");
  await chained(root, "**/*.txt");
  await opaque(root, "**/*.txt");
  await escape(root, "**/*.txt");
  await mutated(root, "**/*.txt");
  await unmodified(root, "**/*.txt");
  await absolute(root, "/src/**");
});

import * as path from "node:path";
function deep(root: string, pattern: string) {
  return glob(pattern, { cwd: path.join(root, "nested", "data") });
}
function middle(root: string, pattern: string) {
  return glob(pattern, { cwd: join(root, process.argv[2], "data") });
}
function computed(root: string, pattern: string) {
  return glob(pattern, { cwd: path["join"](root, "nested") });
}
test("multiple children", async () => {
  const root = await mkdtemp(join(tmpdir(), "sample-"));
  await deep(root, "*.txt");
  await middle(root, "*.txt");
  await computed(root, "*.txt");
});
function aliased(root: string, part: string, pattern: string) {
  const base = join(root, part);
  return glob(pattern, { cwd: join(base, "nested") });
}
test("alias with parent", async () => {
  await aliased(await mkdtemp(join(tmpdir(), "sample-")), "..", "*.txt");
});
