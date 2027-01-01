import { test, expect } from "@jest/globals";
import { jest } from "@jest/globals";
import { createRequire } from "node:module";
jest.doMock("./leaf-j.cjs");
test("literal loads manual", async () => {
  expect(createRequire(import.meta.url)("./leaf-j.cjs")).toBe("manual");
});
