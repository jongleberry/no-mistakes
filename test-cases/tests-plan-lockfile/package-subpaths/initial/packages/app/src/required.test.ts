import { expect, test } from "vitest";

const mini = require("zod/mini");

test("required", () => {
  expect(mini).toBeDefined();
});
