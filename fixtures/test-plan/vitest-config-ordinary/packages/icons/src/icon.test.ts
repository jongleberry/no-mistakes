import { expect, it } from "vitest";
import { icon } from "./icon";

it("returns a value", () => {
  expect(icon(2)).toBeGreaterThan(0);
});
