import {test,expect} from "bun:test"
import {server} from "./server"
test("bundle",async()=>{
  try {
    const page=await (await fetch(new URL("/page",server.url))).text()
    const src=page.match(/src="([^"]+)"/)![1]
    expect(await (await fetch(new URL(src,server.url))).text()).toContain("from-entry")
  } finally {server.stop(true)}
})
