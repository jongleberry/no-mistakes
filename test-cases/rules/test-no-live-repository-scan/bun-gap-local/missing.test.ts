import { mock, test } from "bun:test";
import { scan } from "./scan";
import { readdirSync } from "node:fs";
mock.module("./scan", () => ({ other: () => [] }));
test("missing replacement", () => {
  scan();
  readdirSync(process.cwd());
});
