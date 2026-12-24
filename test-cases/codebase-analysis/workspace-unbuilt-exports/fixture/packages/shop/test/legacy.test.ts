import { expect, it } from "vitest";
import legacy from "../src/legacy.cjs";

it("reads legacy", () => {
  expect(legacy.four.cents).toBe(4);
});
