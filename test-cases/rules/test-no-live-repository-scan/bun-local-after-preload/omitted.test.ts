import { mock, test } from "bun:test";
import { omitted } from "./shelf";
import { readOmitted } from "./reader";
mock.module("./shelf", () => ({ size: () => 2 }));
test("both mocks omit the scanner", () => {
  omitted();
  readOmitted();
});
