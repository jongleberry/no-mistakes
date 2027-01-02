import { expect, test } from "vitest";
import { formatLabel } from "./unrelated";

test("formats label", () => {
  expect(formatLabel(" ok ")).toBe("ok");
});
