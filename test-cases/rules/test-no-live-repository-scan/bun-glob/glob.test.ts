import {test,expect} from "bun:test"
import {globSync} from "node:fs"
test("control",()=>expect(globSync("*.ts")).toContain("glob.test.ts"))
test("bun",()=>expect([...new Bun.Glob("*.ts").scanSync(".")]).toContain("glob.test.ts"))
