import { it, test } from "bun:test";

test.todoIf(false)("test todoIf", () => {});
it.todoIf(false)("it todoIf", () => {});
test.todoIf(false)("test override todoIf", () => {}, { retry: 0 });
it.todoIf(false)("it override todoIf", () => {}, { retry: 0 });
