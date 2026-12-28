import { test } from "bun:test";

test("timeout", () => {}, 10 * 1000);
test("positive", () => {}, +1000);
test("shift", () => {}, 1 << 10);
