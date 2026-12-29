import { test, expect } from "vitest";
import { count } from "../count";
test("total", () => expect(count).toBe(3));
