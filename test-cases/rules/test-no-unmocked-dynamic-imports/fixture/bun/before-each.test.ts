import { beforeEach, describe, expect, mock, test } from "bun:test";
import { load } from "./before-each-lazy";
describe("group", () => {
  beforeEach(() => { mock.module("./before-each-dep", () => ({ a: 2 })); });
  test("load", async () => expect((await load()).a).toBe(2));
});
describe("unrelated", () => { test("other", () => expect(1).toBe(1)); });
