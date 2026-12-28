import { test } from "bun:test";

test.skip("skip", () => {});
test.skip("dynamic", () => {}, JSON.parse("{}"));
test.skipIf(true)("skipIf", () => {});
test.if(false)("if", () => {});
test.todoIf(true)("todoIf", () => {});
