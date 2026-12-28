import { expect, mock, test } from "bun:test";
import { loadA, loadB } from "./shared";
test("a", async () => {
  mock.module("./a", () => ({ value: "a" }));
  expect((await loadA()).value).toBe("a");
});
test("b", async () => {
  mock.module("./b", () => ({ value: "b" }));
  expect((await loadB()).value).toBe("b");
});
