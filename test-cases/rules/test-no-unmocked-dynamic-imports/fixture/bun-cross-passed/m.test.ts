import { test, mock } from "bun:test";
import { middle } from "./src/eager";
test("x", async () => {
  mock.module("./src/dep", () => ({ a: 2 }));
  await middle;
});
