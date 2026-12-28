import { test, mock } from "bun:test";
import { load } from "./late-lazy";
test("late", async () => { await load(); mock.module("./late-dep", () => ({ a: 2 })); });
