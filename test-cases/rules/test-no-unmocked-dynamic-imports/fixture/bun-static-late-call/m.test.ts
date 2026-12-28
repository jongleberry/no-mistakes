import { test, mock } from "bun:test";
import { run } from "./wrapper";
test("late", async () => {
  mock.module("./dep", () => ({ a: 2 }));
  await run();
});
