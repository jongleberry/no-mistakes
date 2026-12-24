import { expect, test } from "vitest";
import { price } from "../src/price";

test("price", () => {
  expect(price(100)).toBe(1);
});
