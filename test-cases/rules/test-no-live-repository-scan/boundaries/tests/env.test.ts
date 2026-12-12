import { it } from "vitest";
import { scan } from "./scan.js";

process.env.LONG_ROOT = "fixtures/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/../../../../../../../../../../../../../../../../../../../../../../../../../../../../../../../../src";
process.env.SHORT_ROOT = "fixtures/data";
it("lists data", () => scan());
