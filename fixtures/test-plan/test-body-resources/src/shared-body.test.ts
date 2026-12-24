import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

test("order has an id", () => {
  const order = JSON.parse(readFileSync("data/shared.json", "utf8"));
  expect(order.id).toBe(1);
});
