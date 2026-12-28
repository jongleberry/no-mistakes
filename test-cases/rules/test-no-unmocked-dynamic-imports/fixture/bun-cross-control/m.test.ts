import { test, mock } from "bun:test";
import { wrapper } from "./src/wrapper";
test("x", async () => {
  mock.module("./src/dep", () => ({ a: 2 }));
  await wrapper();
});
