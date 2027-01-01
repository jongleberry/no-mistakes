import { vi as mocks } from "vitest"
import * as store from "./store.mts"
import { list as inspect } from "./store.mts"
function run(mocks: any) { mocks.spyOn(store, "count") }
run(globalThis)
inspect("fixtures/books")
