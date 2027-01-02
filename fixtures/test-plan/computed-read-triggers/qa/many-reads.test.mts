import { readFileSync } from "node:fs";
import { it, expect } from "vitest";
import { many } from "../src/many.mts";

function computePath(index: number) {
  return `${process.cwd()}/item-${index}.txt`;
}

it("many reads", () => {
  expect(many).toBeTruthy();
  expect(readFileSync(computePath(1), "utf8")).toBeTruthy();
  expect(readFileSync(computePath(2), "utf8")).toBeTruthy();
  expect(readFileSync(computePath(3), "utf8")).toBeTruthy();
  expect(readFileSync(computePath(4), "utf8")).toBeTruthy();
  expect(readFileSync(computePath(5), "utf8")).toBeTruthy();
});
