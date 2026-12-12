import { dirname, join } from "node:path";
import { it } from "vitest";
import { scan } from "./scan.js";

process.env.LONG_ROOT = "fixtures/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/../../../../../../../../../../../../../../../../../../../../../../../../../../../../../../../../src";
process.env.SHORT_ROOT = "fixtures/data";
process.env.LATE_ROOT = "suites/case?/fixtures";
process.env.EARLY_ROOT = "crates/sample/fixtures/**/*.json";
process.env.JOIN_ROOT = join(dirname(import.meta.dirname), "fixtures");
process.env.CLASS_ROOT = "crates/[ab]/fixtures";
process.env.BRACE_ROOT = "fixtures/{../src,ok}/**";
process.env.CHILD_ROOT = `${join(__dirname, "fixtures")}/cases`;
it("lists data", () => scan());
