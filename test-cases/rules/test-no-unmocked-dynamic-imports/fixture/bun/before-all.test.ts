import { beforeAll, describe, expect, mock, test } from "bun:test";
import { load } from "./before-all-lazy";
describe("group", () => {
  beforeAll(() => { mock.module("./before-all-dep", () => ({ a: 2 })); });
  test("load", async () => expect((await load()).a).toBe(2));
});
describe("unrelated", () => { test("other", () => expect(1).toBe(1)); });
