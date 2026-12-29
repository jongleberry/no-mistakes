import { beforeEach, mock, test } from "bun:test";
import { browse } from "./bins";
beforeEach(() => {
  mock.module("./bins", () => ({ browse: mock(() => []) }));
});
test("after hook", () => {
  mock.module("./bins", () => ({ browse: () => ["stone"] }));
  browse();
});
