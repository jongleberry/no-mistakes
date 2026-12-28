import { mock, test, describe } from "bun:test";
if (process.env.ON) describe("setup", () => { mock.module("./suite", () => ({ a: 2 })); });
test("x", () => import("./suite"));
