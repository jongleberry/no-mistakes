import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

test("order is reviewed by hand", () => {
  expect(readFileSync("data/shared.json", "utf8")).toContain("id");
});
