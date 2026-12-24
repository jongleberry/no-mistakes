import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const order = JSON.parse(readFileSync("data/shared.json", "utf8"));

test("order has an id", () => {
  expect(order.id).toBe(1);
});
