import { vi as mocks } from "vitest"
import * as store from "./store.mts"
import { list as inspect } from "./store.mts"
mocks.spyOn = replace
mocks.spyOn(store, "count")
inspect("fixtures/books")
