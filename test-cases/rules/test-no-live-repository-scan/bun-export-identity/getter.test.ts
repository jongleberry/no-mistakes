import { mock, test } from "bun:test";
import * as actual from "./getter";
import { inventory } from "./getter";
mock.module("./getter", () => ({ get inventory() { return actual.inventory; } }));
test("forward", () => inventory());
