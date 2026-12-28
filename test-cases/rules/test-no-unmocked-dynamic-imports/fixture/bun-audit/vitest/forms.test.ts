import { test, expect } from "vitest";
test("0", { retry: 2 }, () => expect(1).toBe(1));
test.runIf(true)("1", { retry: 2 }, () => expect(1).toBe(1));
test.skipIf(false)("2", { retry: 2 }, () => expect(1).toBe(1));
test.skipIf(false)("3", { retry: 2 }, () => expect(1).toBe(1));
test.each([1])("4", { retry: 2 }, () => expect(1).toBe(1));
test.concurrent("5", { retry: 2 }, () => expect(1).toBe(1));
test.sequential("6", { retry: 2 }, () => expect(1).toBe(1));
