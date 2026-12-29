import { describe, mock, test } from "bun:test";
import { browse } from "./bins";
describe("first", () => {
  mock.module("./bins", () => ({ browse: mock(() => []) }));
  test("first suite", () => browse());
});
describe("second", () => {
  mock.module("./bins", () => ({ browse: () => ["silt"] }));
});
