import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { bundleEntries } from "@scan/bundle.js";

test("bundles an owned directory", () => {
  const directory = mkdtempSync(join(tmpdir(), "bundle-"));
  return bundleEntries(directory);
});
