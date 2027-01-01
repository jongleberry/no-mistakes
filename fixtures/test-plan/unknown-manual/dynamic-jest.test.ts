import { test, expect } from "@jest/globals";
import { jest } from "@jest/globals";
import { createRequire } from "node:module";
const path = process.env.MOCK_PATH || "./leaf-j.cjs";
jest.doMock(path);
test("dynamic loads manual", async () => {
  expect(createRequire(import.meta.url)("./leaf-j.cjs")).toBe("manual");
});
