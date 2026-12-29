import { label } from "./helper"

if (import.meta.vitest) {
  const { expect, test } = import.meta.vitest
  test("label", () => expect(label).toBe("Open"))
}
