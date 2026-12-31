import { readFileSync } from "node:fs";
import { it, expect } from "vitest";
import { unrelated } from "../src/unrelated.mts";

function computeOther(name: string) {
  return `${process.cwd()}/${name}`;
}

it("unreached", () => {
  expect(unrelated).toBeTruthy();
  expect(readFileSync(computeOther("other.txt"), "utf8")).toBeTruthy();
});
