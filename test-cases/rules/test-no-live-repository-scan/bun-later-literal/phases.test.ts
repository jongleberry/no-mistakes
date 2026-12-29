import { beforeAll, beforeEach, mock, test } from "bun:test";
import { browse } from "./bins";
beforeEach(() => {
  mock.module("./bins", () => ({ browse: () => ["clay"] }));
});
beforeAll(() => {
  mock.module("./bins", () => ({ browse: mock(() => []) }));
});
test("beforeEach follows beforeAll", () => browse());
