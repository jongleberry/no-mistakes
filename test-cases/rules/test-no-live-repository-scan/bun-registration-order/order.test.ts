import { mock, test } from "bun:test";
import { duringTest, replaced } from "./archive";
import { read } from "./reader";
mock.module("./archive", () => ({ size: () => 4 }));
duringTest();
read();
mock.module("./archive", () => ({
  duringTest: () => [],
  throughHelper: () => Promise.resolve([]),
  replaced: () => [],
}));
test("after registration", () => replaced());
