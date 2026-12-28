import { mock, beforeEach, beforeAll, test } from "bun:test";
function load() { return import("./reused"); }
function setup() { mock.module("./reused", () => ({ a: 2 })); }
beforeEach(load);
beforeAll(load);
beforeAll(setup);
test("x", () => {});
