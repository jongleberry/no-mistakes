import { mock, test } from "bun:test";
import "./eager";
import { load } from "./unrelated";
test("only the helper runs during initialization", async () => {
  mock.module("./dep", () => ({ a: 2 }));
  await load();
});
