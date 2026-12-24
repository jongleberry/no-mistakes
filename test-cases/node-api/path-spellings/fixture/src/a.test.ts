import { expect, test } from "vitest";
import { a } from "./a";

test("a", () => {
  expect(a).toBe(2);
});
