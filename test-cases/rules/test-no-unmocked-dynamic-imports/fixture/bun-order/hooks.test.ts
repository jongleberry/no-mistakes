import { beforeAll, beforeEach, expect, mock, test } from "bun:test";
import { load } from "./hooks-loader";
beforeEach(async () => {
  expect((await load()).value).toBe("mock");
});
beforeAll(() => {
  mock.module("./hooks-dep", () => ({ value: "mock" }));
});
test("beforeAll precedes beforeEach", () => {});
