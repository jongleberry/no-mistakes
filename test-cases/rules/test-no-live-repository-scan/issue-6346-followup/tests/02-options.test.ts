import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { scanInbox } from "../src/options.js";

test("scans a local inbox", async () => {
  const inbox = await mkdtemp(join(tmpdir(), "inbox-"));
  await scanInbox({ localDir: inbox });
});
