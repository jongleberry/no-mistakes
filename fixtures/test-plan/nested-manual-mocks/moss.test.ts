import { jest, test } from "@jest/globals";

test("moss", () => {
  jest.doMock("./clock");
  return import("./clock");
});
