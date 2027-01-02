import { it, expect } from "vitest";
import { shared } from "../src/shared.mts";
import { loadDynamic } from "./dynamic-helper.mts";

it("diamond", () => {
  expect(shared).toBeTruthy();
  expect(loadDynamic("palette.txt")).toBeTruthy();
});
