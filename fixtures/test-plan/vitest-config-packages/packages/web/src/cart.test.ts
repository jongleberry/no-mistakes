import { expect, it } from "vitest";
import { cart } from "./cart";

it("returns a value", () => {
  expect(cart(2)).toBeGreaterThan(0);
});
