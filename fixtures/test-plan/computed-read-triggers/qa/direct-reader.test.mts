import { readFileSync } from "node:fs";
import { it, expect } from "vitest";
import { directOnly } from "../src/direct-only.mts";

function computePath(name: string) {
  return `${process.cwd()}/${name}`;
}

it("direct reader", () => {
  expect(directOnly).toBeTruthy();
  expect(readFileSync(computePath("palette.txt"), "utf8")).toBeTruthy();
});
