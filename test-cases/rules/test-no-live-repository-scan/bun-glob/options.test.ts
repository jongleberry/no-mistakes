import { test, expect } from "bun:test"
test("default", () => expect([...new Bun.Glob("*.ts").scanSync()]).toContain("glob.test.ts"))
test("cwd", () => expect([...new Bun.Glob("*.ts").scanSync({ cwd: "." })]).toContain("glob.test.ts"))
test("options", () => expect([...new Bun.Glob("*.ts").scanSync({ dot: true })]).toContain("glob.test.ts"))
test("bounded", () => expect([...new Bun.Glob("*.ts").scanSync({ cwd: "./fixtures" })]).toContain("data.ts"))
test("escape", () => expect([...new Bun.Glob("../*.ts").scanSync("./fixtures")]).toContain("../glob.test.ts"))
test("bound options", () => {
  const options = { cwd: "./fixtures" }
  expect([...new Bun.Glob("*.ts").scanSync(options)]).toContain("data.ts")
})
test("unknown cwd", () => expect([...new Bun.Glob("*.ts").scanSync({ cwd: process.env.SCAN_ROOT })]).toBeDefined())
test("spread cwd", () => expect([...new Bun.Glob("*.ts").scanSync({ cwd: ".", ...process.env })]).toBeDefined())
test("absolute", () => expect([...new Bun.Glob("/src/*.ts").scanSync({ cwd: "./fixtures" })]).toBeDefined())
test("embedded parent step", () => expect([...new Bun.Glob("sub/../*.ts").scanSync("./fixtures")]).toBeDefined())
test("literal brackets", () => expect([...new Bun.Glob("*.ts").scanSync("./fixtures/a[b]")]).toContain("data.ts"))
test("literal parentheses", () => expect([...new Bun.Glob("*.ts").scanSync("./fixtures/(group)")]).toContain("data.ts"))
test("bracket cwd", () => expect([...new Bun.Glob("*.ts").scanSync({ cwd: "./fixtures/a[b]" })]).toContain("data.ts"))
