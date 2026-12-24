import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";

test("reads the configured order", () => {
  expect(readFileSync(process.env.ORDER_FILE ?? "", "utf8")).toBeTruthy();
});

test("reads a joined path", () => {
  expect(readFileSync(join(import.meta.dirname, "../data/shared.json"), "utf8")).toBeTruthy();
});
