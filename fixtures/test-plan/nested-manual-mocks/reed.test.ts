import { jest, test } from "@jest/globals";

test("reed", () => {
  jest.mock("./clock");
  return import("./clock");
});
