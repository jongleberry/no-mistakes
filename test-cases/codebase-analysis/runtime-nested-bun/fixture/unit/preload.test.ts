import { expect, test } from "bun:test";

test("nested configuration loaded", () => {
  expect(process.env.SYNTHETIC_PRELOAD).toBe("loaded");
});
