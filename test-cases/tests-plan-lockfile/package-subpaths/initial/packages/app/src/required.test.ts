import { expect, test } from "vitest";

const mini = require("@fixture/schema/mini");

test("required", () => {
  expect(mini).toBeDefined();
});
