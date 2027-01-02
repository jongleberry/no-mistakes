import { expect, test } from "vitest";
import { bridge } from "./a-clean-bridge.mts";
import { scan } from "./z-bad-glob-helper.mts";

test("diamond", () => {
  expect(bridge()).toBe(1);
  expect(scan).toBeTypeOf("function");
});
