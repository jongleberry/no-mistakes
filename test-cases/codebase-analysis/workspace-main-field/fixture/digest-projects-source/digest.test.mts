import { test, expect } from "vitest"
import { digest } from "./workers/digest.mjs"
test("digest", () => { expect(digest()).toBe("digest") })
