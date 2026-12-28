import { beforeAll, beforeEach, describe, mock, test } from "bun:test";
describe("child", () => {
  beforeAll(async () => {
    await import("parent-all");
    await import("parent-each");
  });
  beforeEach(async () => {
    await import("parent-each");
    await import("later-each");
  });
  beforeEach(() => {
    mock.module("later-each", () => ({}));
  });
  test("nested", () => {});
});
beforeEach(() => {
  mock.module("parent-each", () => ({}));
});
beforeAll(() => {
  mock.module("parent-all", () => ({}));
});
