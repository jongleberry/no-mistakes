import { jest, test } from "@jest/globals";

test("local clock", () => {
  jest.doMock("./clock", () => ({ default: 1 }));
  jest.unmock("./clock");
});
