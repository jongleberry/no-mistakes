import { test } from "bun:test";
import { log } from "./logger";
import { readdirSync } from "node:fs";
test("logged", () => {
  log();
  readdirSync(process.cwd());
});
