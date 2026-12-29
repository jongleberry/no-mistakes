import { mock, test } from "bun:test";
import { readdirSync } from "node:fs";
import { scan } from "./scan";
if (process.env.MOCK) mock.module("./scan", () => ({ scan: () => [] }));
test("mixed", () => {
  scan();
  readdirSync(process.cwd());
});
