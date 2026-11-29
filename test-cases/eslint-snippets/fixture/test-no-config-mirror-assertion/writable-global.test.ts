/* global mirrorPlain: writable, mirrorDestructured: writable */
import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

it("ignores an assertion after replacing a writable global", () => {
  mirrorPlain = readFileSync("config.json", "utf8");
  mirrorPlain = "stub";
  expect(mirrorPlain).toBe("stub");
});

it("ignores an assertion after replacing a writable global through destructuring", () => {
  mirrorDestructured = readFileSync("config.json", "utf8");
  ({ mirrorDestructured } = { mirrorDestructured: "stub" });
  expect(mirrorDestructured).toBe("stub");
});
