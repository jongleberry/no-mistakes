import { test, expect } from "bun:test"
import raw from "./index.html" with { type: "text" }
test("raw HTML", () => expect(raw).toContain("client.ts"))
