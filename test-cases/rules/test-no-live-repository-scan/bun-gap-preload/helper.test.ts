import { test } from "bun:test";
import { run } from "./helper";
import { readdirSync } from "node:fs";
test("mixed", () => {
  run();
  readdirSync(process.cwd());
});
