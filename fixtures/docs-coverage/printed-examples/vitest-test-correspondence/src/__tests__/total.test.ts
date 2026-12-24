import { expect, test } from "vitest";
import { total } from "../total";

test("adds prices", () => {
  expect(total([1, 2])).toBe(3);
});
