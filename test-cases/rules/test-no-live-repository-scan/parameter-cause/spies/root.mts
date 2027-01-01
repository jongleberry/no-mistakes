import { vi as mocks } from "vitest"
import * as store from "./store.mts"
import { list as inspect } from "./store.mts"
import { readdirSync } from "node:fs"

mocks.spyOn(store, "count")
inspect("fixtures/books")
const directory = new URL("./catalog/", import.meta.url)
for (const entry of readdirSync(directory)) console.log(entry)
