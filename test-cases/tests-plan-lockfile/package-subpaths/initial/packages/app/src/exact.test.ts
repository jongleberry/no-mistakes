import { expect, test } from "vitest";
import { exact } from "./exact";

test("exact", () => {
  expect(exact.parse("a")).toBe("a");
});
