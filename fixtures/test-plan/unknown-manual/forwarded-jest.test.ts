import { test, expect } from "@jest/globals";
import { runner as jest } from "./bridge.js";
import { createRequire } from "node:module";
jest.doMock("./leaf-j.cjs");
test("forwarded loads manual", async () => {
  expect(createRequire(import.meta.url)("./leaf-j.cjs")).toBe("manual");
});
