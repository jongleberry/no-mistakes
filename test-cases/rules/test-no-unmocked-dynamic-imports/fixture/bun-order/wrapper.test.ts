import { mock, test } from "bun:test";
import { run } from "./wrapper";
test("early wrapper mock", async () => {
  mock.module("./wrapper-dep", () => ({ value: "mock" }));
  await run();
});
