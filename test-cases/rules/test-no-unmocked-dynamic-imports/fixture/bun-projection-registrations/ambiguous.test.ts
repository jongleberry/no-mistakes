import { mock, test, beforeEach } from "bun:test";
let setup = () => { mock.module("./ambiguous", () => ({ a: 2 })); };
if (process.env.OFF) setup = () => {};
beforeEach(setup);
test("x", () => import("./ambiguous"));
