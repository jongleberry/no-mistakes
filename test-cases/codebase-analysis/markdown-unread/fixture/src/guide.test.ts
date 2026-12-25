import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const guide = readFileSync("docs/guide.md", "utf8");

test("reads the guide", () => {
  expect(guide).toContain("Guide");
});
