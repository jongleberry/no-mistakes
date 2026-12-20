import { test } from "node:test";
import { answer } from "../src/value.js";

test("value is defined", () => {
  if (answer !== 42) throw new Error("unexpected value");
});
