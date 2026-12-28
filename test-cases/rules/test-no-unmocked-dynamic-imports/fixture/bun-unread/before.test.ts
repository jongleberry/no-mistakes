import { mock, test } from "bun:test";
test("loads first", async () => {
  await import("./a");
  mock.module(process.env.TARGET!, () => ({ a: 2 }));
});
