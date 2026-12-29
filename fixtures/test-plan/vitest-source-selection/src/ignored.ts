import { price } from "./price"

if (import.meta.vitest) {
  import.meta.vitest.test("ignored", () => import.meta.vitest.expect(price).toBe(4))
}
