import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { scanInbox } from "../src/inbox.js";

test("scans a local inbox", async () => {
  const directory = await mkdtemp(join(tmpdir(), "inbox-"));
  return scanInbox({ localDir: directory });
});
