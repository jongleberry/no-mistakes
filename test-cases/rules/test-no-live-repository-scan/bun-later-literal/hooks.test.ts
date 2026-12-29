import { beforeAll, beforeEach, mock, test } from "bun:test";
import { browse } from "./bins";
beforeEach(() => {
  mock.module("./bins", () => ({ browse: mock(() => []) }));
});
beforeAll(() => {
  mock.module("./bins", () => ({ browse: () => ["silt"] }));
});
test("execution differs from declaration order", () => browse());
