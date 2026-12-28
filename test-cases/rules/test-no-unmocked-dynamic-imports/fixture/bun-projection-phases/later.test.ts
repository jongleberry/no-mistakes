import { mock, beforeAll, test } from "bun:test";
function load() { return import("./later"); }
if (process.env.CHECK) beforeAll(load);
test("x", () => { mock.module("./later", () => ({ a: 2 })); });
