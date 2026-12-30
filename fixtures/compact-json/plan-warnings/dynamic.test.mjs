import { readFileSync } from "node:fs";
import { test } from "vitest";

test("reads first dynamic file", () => {
  readFileSync(process.env.FILE, "utf8");
});

test("reads second dynamic file", () => {
  readFileSync(process.env.SECOND, "utf8");
});
