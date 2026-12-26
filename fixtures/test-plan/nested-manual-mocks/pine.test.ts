import { jest, test } from "@jest/globals";

test("pine", () => {
  jest.doMock?.("./clock");
  return import("./clock");
});
