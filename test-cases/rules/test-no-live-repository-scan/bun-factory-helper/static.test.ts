import { mock, test } from "bun:test";
import { readdirSync } from "node:fs";
import { run } from "./helper";
mock.module("./clean", () => ({ list: () => readdirSync(process.cwd()) }));
test("factory", async () => run());
