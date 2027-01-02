import { vi as mocks } from "vitest"
import * as store from "./store.mts"
import { list as inspect } from "./store.mts"
const other = store
mocks.spyOn(other, "count")
inspect("fixtures/books")
