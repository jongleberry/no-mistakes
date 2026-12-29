import { price } from "./price"

export const total = price * 2
if (import.meta.vitest) {
  const { test, expect } = import.meta.vitest
  test("total", () => expect(total).toBe(8))
}
