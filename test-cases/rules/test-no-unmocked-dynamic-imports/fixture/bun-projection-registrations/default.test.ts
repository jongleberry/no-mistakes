import { mock, test } from "bun:test";
function setup(x: unknown = mock.module("./default", () => ({ a: 2 }))) {}
setup(true);
test("x", () => import("./default"));
