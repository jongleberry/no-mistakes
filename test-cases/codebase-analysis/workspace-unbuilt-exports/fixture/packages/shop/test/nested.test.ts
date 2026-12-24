import { expect, it } from "vitest";
import { triangle } from "../src/nested";

it("reads nested", () => {
  expect(triangle.sides).toBe(3);
});
