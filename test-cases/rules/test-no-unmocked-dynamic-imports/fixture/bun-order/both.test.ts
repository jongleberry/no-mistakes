import { test, mock } from "bun:test";
import { load } from "./both-lazy";
test("one", async () => { mock.module("./both-dep", () => ({ a: 2 })); await load(); });
test("two", async () => { mock.module("./both-dep", () => ({ a: 2 })); await load(); });
