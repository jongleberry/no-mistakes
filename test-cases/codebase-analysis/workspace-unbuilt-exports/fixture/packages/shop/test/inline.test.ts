import { expect, it } from "vitest";
import { three } from "../src/inline";

it("reads inline", () => {
  expect(three.cents).toBe(3);
});
