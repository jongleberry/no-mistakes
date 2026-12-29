import { test } from "bun:test";
import { readdirSync } from "node:fs";
test("direct", () => readdirSync(process.cwd()));
