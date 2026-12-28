import { test as other, mock as unrelated } from "another";
import type { test as typed, vi, mock } from "bun:test";
function test() {}
test.skip("local", () => {});
other.only("other", () => {});
typed.todo("type");
vi.mock("./dep", () => ({}));
mock.module("./dep", () => ({}));
unrelated.module("./dep", () => ({}));
import { test as nodeTest } from "node:test";
import { test as jestTest } from "@jest/globals";
import { mock as double } from "bun:test";
nodeTest.skip("node", () => {});
jestTest.skip("jest", () => {});
double(() => 1);
import type { expect as check } from "bun:test";
check(Date.now() - start).toBeLessThan(100);
import * as runner from "bun:test";
runner.mock(() => 1);
function shadow(test, mock, vi) {
  test.skip("shadow", () => {});
  mock.module("./dep", () => ({}));
  vi.mock("./dep", () => ({}));
}
