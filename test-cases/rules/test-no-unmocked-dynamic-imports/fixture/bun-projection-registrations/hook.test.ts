import { mock, test, beforeEach } from "bun:test";
if (process.env.ON) beforeEach(() => { mock.module("./hook", () => ({ a: 2 })); });
test("x", () => import("./hook"));
