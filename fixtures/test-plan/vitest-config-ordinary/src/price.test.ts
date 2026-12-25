import { expect, it } from "vitest";
import { price } from "./price";

it("returns a value", () => {
  expect(price(2)).toBeGreaterThan(0);
});
