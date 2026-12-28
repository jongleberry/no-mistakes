import { beforeEach, describe, expect, mock, test } from "bun:test";
import { load } from "./before-each-control-lazy";
describe("sibling", () => { test("load", async () => expect((await load()).a).toBe(1)); });
describe("group", () => {
  beforeEach(() => { mock.module("./before-each-control-dep", () => ({ a: 2 })); });
  test("other", () => expect(1).toBe(1));
});
