import { test, expect } from "bun:test";
test("0", () => expect(1).toBe(1), { retry: 2 });
test.if(true)("1", () => expect(1).toBe(1), { retry: 2 });
test.skipIf(false)("2", () => expect(1).toBe(1), { retry: 2 });
test.todoIf(false)("3", () => expect(1).toBe(1), { retry: 2 });
test.each([1])("4", () => expect(1).toBe(1), { retry: 2 });
test.concurrent("5", () => expect(1).toBe(1), { retry: 2 });
test.serial("6", () => expect(1).toBe(1), { retry: 2 });
