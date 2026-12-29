import { mock, test } from "bun:test";
import { readdirSync } from "node:fs";
mock.module(process.env.TARGET, () => ({}));
test("direct", () => readdirSync(process.cwd()));
