import {test,expect} from "bun:test"
test("construct",()=>expect(new Bun.Glob("*.ts")).toBeDefined())
test("bounded",()=>expect([...new Bun.Glob("*.ts").scanSync("./fixtures")]).toContain("data.ts"))
function shadow(Bun: any) { return new Bun.Glob("*.ts").scanSync(".") }
test("shadow",()=>expect(shadow({Glob:class {scanSync(){return []}}})).toEqual([]))
