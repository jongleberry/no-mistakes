import { test, expect } from "@jest/globals";
import { jest } from "@jest/globals";
import { createRequire } from "node:module";
const path = process.env.SECOND ? "./other-j.cjs" : "./leaf-j.cjs";
jest.doMock(path);
test("union loads manual", async () => {
  expect(createRequire(import.meta.url)("./leaf-j.cjs")).toBe("manual");
});
