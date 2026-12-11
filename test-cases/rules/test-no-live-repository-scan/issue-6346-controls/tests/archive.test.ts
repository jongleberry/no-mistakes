import { test } from "vitest";
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { zipDir } from "../src/archive.js";
import * as archive from "../src/archive.js";
declare function dispatch(loaded: typeof archive): void;
test("escapes the namespace despite a known caller", async () => {
  const root = await mkdtemp(join(tmpdir(), "scan-"));
  await zipDir(root);
  dispatch(archive);
});
