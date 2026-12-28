import { it, test } from "bun:test";

const cases = [1];

test.each(cases)("test each", () => {});
it.each(cases)("it each", () => {});
test.each(cases)("test override each", () => {}, { retry: 0 });
it.each(cases)("it override each", () => {}, { retry: 0 });
