import { expect, test } from "vitest";
import { price } from "../src/price";

test("prices another kind", { retry: 2 }, () => {
  expect(price("b")).toBe(2);
});
