import { test, expect } from "vitest";
import { count } from "./count";
test("count", () => expect(count).toBe(8));
