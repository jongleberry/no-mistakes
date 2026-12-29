import { mock, test } from "bun:test";
import { readdirSync } from "node:fs";
import { list } from "./clean";
function run() { return list(); }
mock.module("./clean", () => ({ list: () => readdirSync(process.cwd()) }));
test("factory", async () => run());
