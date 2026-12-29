import { test } from "bun:test"
test("unrelated", () => {})
function shadow(Bun: any) { return Bun.file("data.txt") }
test("shadow", () => { shadow({ file: () => "local" }) })
