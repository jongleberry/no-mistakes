import { expect, test } from "vitest";
import { total } from "../../src/b";

test("reads the order total", () => {
  expect(total).toBe(2);
});
