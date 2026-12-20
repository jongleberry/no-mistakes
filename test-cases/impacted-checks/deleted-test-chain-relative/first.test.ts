import { test } from "vitest";
import { value } from "./src/value";

test("first reads the deleted value", () => {
  if (value !== "relative") throw new Error("unexpected value");
});
