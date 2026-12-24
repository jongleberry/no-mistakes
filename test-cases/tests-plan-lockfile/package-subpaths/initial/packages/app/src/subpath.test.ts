import { expect, test } from "vitest";
import { subpath } from "./subpath";

test("subpath", () => {
  expect(subpath.parse("a")).toBe("a");
});
