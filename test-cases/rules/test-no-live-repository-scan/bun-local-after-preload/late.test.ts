import { mock, test } from "bun:test";
import { early } from "./shelf";
import { readEarly } from "./reader";
early();
readEarly();
mock.module("./shelf", () => ({ early: () => [], earlyViaHelper: () => [] }));
test("registered later", () => {});
