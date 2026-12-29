import { test } from "bun:test";
import { readdirSync } from "node:fs";
import "./init";
test("mixed", () => readdirSync(process.cwd()));
