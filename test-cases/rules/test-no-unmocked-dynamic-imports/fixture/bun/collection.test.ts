import { describe, expect, mock, test } from "bun:test";
import { load } from "./collection-lazy";
describe("earlier", () => { test("load", async () => expect((await load()).a).toBe(2)); });
describe("group", () => {
  mock.module("./collection-dep", () => ({ a: 2 }));
  test("load", async () => expect((await load()).a).toBe(2));
});
describe("later", () => { test("load", async () => expect((await load()).a).toBe(2)); });
