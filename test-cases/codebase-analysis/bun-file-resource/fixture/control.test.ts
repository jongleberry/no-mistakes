import {test,expect} from "bun:test"
import {readFileSync} from "node:fs"
test("fs",()=>expect(readFileSync("data.txt","utf8")).toContain("hello"))
