import { test } from "bun:test";
import { readdirSync } from "node:fs";
test("other", () => readdirSync(process.cwd()));
