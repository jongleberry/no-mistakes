import { test, expect } from "bun:test";
import { readFileSync } from "node:fs";
import definition from "./db/imported.sql" with { type: "text" };

test("item schema", () => {
  expect(definition).toContain("items");
  expect(readFileSync("db/read.sql", "utf8")).toContain("items");
});
