import { expect, it } from "vitest";
import { two } from "../src/value";

it("reads value", () => {
  expect(two.cents).toBe(2);
});
