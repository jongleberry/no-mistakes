import { expect, test, vi } from "vitest";
import { total } from "./total";

vi.mock(import("./price"), () => ({ price: () => 5 }));

test("total", () => {
  expect(total()).toBe(5);
});
