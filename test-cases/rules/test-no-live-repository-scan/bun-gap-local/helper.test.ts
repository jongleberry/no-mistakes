import { mock, test } from "bun:test";
import { readdirSync } from "node:fs";
import { run } from "./helper";
if (process.env.MOCK) mock.module("./scan", () => ({ scan: () => [] }));
test("mixed", () => {
  run();
  readdirSync(process.cwd());
});
