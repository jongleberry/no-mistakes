import { join } from "node:path";
import { globSync } from "node:fs";
import { glob } from "fast-glob";
import { it } from "vitest";
import { packageEnvironment } from "../scan.js";

const list = (pattern: string) => glob(pattern);
const read = (pattern: string) => globSync(pattern);
list(join(import.meta.dirname, "fixtures/*.json"));
read(join(import.meta.dirname, "fixtures/*.json"));
process.env.GROUP_ROOT = join(import.meta.dirname, "fixtures/*.json");
it("checks providers", () => packageEnvironment());
