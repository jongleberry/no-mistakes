import { expect, it } from "vitest";
import { order } from "./order";

it("returns a value", () => {
  expect(order(2)).toBeGreaterThan(0);
});
