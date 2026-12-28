import { test, mock } from "bun:test";
import { load } from "./unused-lazy";
test("one", async () => { mock.module("./unused-dep", () => ({ a: 2 })); await load(); });
test("other", () => {});
