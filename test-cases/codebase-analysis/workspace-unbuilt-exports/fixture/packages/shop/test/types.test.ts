import { expect, it } from "vitest";
import { zero } from "../src/types";

it("reads types", () => {
  expect(zero.cents).toBe(0);
});
