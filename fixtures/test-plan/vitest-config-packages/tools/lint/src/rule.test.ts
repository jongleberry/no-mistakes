import { expect, it } from "vitest";
import { rule } from "./rule";

it("returns a value", () => {
  expect(rule(2)).toBeGreaterThan(0);
});
