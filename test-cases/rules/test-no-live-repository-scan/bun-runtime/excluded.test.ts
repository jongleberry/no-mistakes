import { test } from "bun:test";
import { readdirSync } from "node:fs";
test("excluded", () => readdirSync(process.cwd()));
