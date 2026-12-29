import { mock, test } from "bun:test";
import { readdirSync } from "node:fs";
import { scan } from "./scan";
mock.module("./scan", () => ({ scan: mock(() => []) }));
test("mixed", () => {
  scan();
  readdirSync(process.cwd());
});
