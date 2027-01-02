import { vi as mocks } from "vitest"
import * as store from "./store.mts"
import { list as inspect } from "./store.mts"
mocks.spyOn(store, "list")
inspect("fixtures/books")
