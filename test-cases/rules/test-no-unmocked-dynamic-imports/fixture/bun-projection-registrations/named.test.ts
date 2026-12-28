import { mock, test, beforeEach } from "bun:test";
function setup() { mock.module("./named", () => ({ a: 2 })); }
beforeEach(setup);
test("x", () => import("./named"));
