import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const broken = readFileSync("docs/broken.md", "utf8");

test("reads the broken page", () => {
  expect(broken).toContain("Broken");
});
