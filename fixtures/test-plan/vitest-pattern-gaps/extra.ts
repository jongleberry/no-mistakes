import { label } from "./helper"

if (import.meta.vitest) {
  const { test, expect } = import.meta.vitest
  test("extra", () => expect(label).toBeTruthy())
}
