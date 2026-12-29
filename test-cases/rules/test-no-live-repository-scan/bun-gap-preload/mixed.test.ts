import { test } from "bun:test";
import { scan } from "./scan";
import { readdirSync } from "node:fs";
test("mixed", () => {
  scan();
  readdirSync(process.cwd());
});
