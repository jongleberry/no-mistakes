import { expect, test } from "vitest";
import { copy } from "./direct";

test("copy keeps the id", () => {
  expect(copy("a")).toBe("a");
});
