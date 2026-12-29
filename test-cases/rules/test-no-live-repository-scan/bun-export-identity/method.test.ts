import { mock } from "bun:test";
mock.module("./method", () => ({ inventory: function () { return []; } }));
import { test } from "bun:test";
import { inventory } from "./method";
test("direct", () => inventory());
