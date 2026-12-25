import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

test("entries", () => {
  const entries = JSON.parse(readFileSync("labels/read.json", "utf8"));
  expect(entries).toHaveLength(2);
});
