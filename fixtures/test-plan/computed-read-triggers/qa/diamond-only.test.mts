import { it, expect } from "vitest";
import { diamondOnly } from "../src/diamond-only.mts";
import { loadDiamond } from "./z-diamond-helper.mts";

it("diamond only", () => {
  expect(diamondOnly).toBeTruthy();
  expect(loadDiamond("palette.txt")).toBeTruthy();
});
