import { test } from "bun:test";

const args = [() => {}, { retry: 0 }] as const;
test("second", ...args);
