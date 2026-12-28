import {test,expect} from "bun:test"
test("file",async()=>expect(await Bun.file("data.txt").text()).toContain("hello"))
