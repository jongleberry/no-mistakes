import { beforeAll, describe, expect, mock, test } from "bun:test";
import { load } from "./before-all-control-lazy";
describe("sibling", () => { test("load", async () => expect((await load()).a).toBe(1)); });
describe("group", () => {
  beforeAll(() => { mock.module("./before-all-control-dep", () => ({ a: 2 })); });
  test("other", () => expect(1).toBe(1));
});
