import { expect, it } from "vitest";
import { money } from "./money";

it("returns a value", () => {
  expect(money(2)).toBeGreaterThan(0);
});
