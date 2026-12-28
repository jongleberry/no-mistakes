import { mock, beforeEach, beforeAll, test } from "bun:test";
function load() { return import("./guarded"); }
function setup() { mock.module("./guarded", () => ({ a: 2 })); }
beforeEach(load);
if (process.env.EARLY) beforeAll(load);
beforeAll(setup);
test("x", () => {});
