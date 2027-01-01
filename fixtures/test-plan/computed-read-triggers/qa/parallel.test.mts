import { it, expect } from "vitest";
import { cleanValue } from "./a-clean-bridge.mts";
import { loadDynamic } from "./dynamic-helper.mts";

it("parallel", () => {
  expect(cleanValue()).toBeTruthy();
  expect(loadDynamic("palette.txt")).toBeTruthy();
});
