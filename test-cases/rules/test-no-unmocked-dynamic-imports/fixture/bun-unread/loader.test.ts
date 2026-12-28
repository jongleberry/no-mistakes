import { mock, test } from "bun:test";
import { load } from "./lazy";
test("two calls", async () => {
  await load();
  mock.module(process.env.TARGET!, () => ({ a: 2 }));
  await load();
});
