import { beforeEach, mock, test } from "bun:test";
import { browse } from "./bins";
beforeEach(() => {
  mock.module("./bins", () => ({ browse: mock(() => []) }));
  mock.module("./bins", () => ({ browse: () => ["clay"] }));
});
test("ordered in hook", () => browse());
