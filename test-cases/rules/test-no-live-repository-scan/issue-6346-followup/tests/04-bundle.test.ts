import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "vitest";
import { bundleEntries } from "../src/bundle.js";
test("bundles an owned directory", () => bundleEntries(mkdtempSync(join(tmpdir(), "bundle-"))));
