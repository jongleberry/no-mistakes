import { scan as sibling } from "./receiver.js";
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { scan as dotted } from "./dot.js";
import { scan as bracket } from "./bracket.js";
import { scan as mixed } from "./mixed.js";
import { scan as direct } from "./direct.js";
import { scan as escaped } from "./escape.js";
import { scan as live } from "./live.js";

test("scans", async () => {
  const root = await mkdtemp(join(tmpdir(), "sample-"));
  await dotted(root);
  await bracket(root);
  await mixed(root);
  await direct(root);
  await escaped(root);
  await sibling(root);
  await live(process.cwd());
});
