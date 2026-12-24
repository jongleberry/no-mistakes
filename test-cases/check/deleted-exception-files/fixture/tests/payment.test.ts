import { expect, test } from "vitest";
import { price } from "../src/price";

test("prices a kind", () => {
  expect(price("a")).toBe(1);
});
