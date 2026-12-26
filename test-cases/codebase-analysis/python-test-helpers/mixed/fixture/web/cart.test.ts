import { expect, it } from "vitest";
import { count } from "./cart";

it("counts", () => {
  expect(count(["tea"])).toBe(1);
});
