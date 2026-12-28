import { mock, test } from "bun:test";
import { load } from "./barrel";
await load();
mock.module("./barrel-dep", () => ({ value: "mock" }));
test("late barrel mock", () => {});
