import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { beforeEach, test } from "vitest";
import { join } from "node:path";
import { listParent } from "../src/parent.js";
let root: string;
beforeEach(async () => {
  root = await mkdtemp(join(tmpdir(), "scan-"));
});
test("lists the parent of a fixture file", async () => {
  await listParent(join(root, "notes.txt"));
});
