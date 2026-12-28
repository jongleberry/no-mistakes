import { mock, test } from "bun:test";
test("registers first", async () => {
  mock.module(process.env.TARGET!, () => ({ a: 2 }));
  await import("./a");
});
