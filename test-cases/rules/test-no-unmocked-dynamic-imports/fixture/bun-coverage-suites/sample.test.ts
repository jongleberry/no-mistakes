import { beforeEach, describe, mock, test } from "bun:test";
async function load() {
  await import("./dep");
  await import("./other");
}
describe("first", () => {
  beforeEach(() => {
    mock.module("./dep", () => ({}));
    mock.module("./other", () => ({}));
  });
  test("first", load);
});
describe("second", () => {
  beforeEach(() => mock.module("./dep.ts", () => ({})));
  test("second", load);
});
