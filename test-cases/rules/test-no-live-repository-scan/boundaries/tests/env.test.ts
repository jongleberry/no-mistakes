import { dirname, join } from "node:path";
import { it } from "vitest";
import { scan } from "./scan.js";

process.env.LONG_ROOT = "fixtures/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/../../../../../../../../../../../../../../../../../../../../../../../../../../../../../../../../src";
process.env.SHORT_ROOT = "fixtures/data";
process.env.LATE_ROOT = "crates/**/fixtures/*.json";
process.env.EARLY_ROOT = "crates/sample/fixtures/**/*.json";
process.env.JOIN_ROOT = join(dirname(import.meta.dirname), "fixtures");
it("lists data", () => scan());
