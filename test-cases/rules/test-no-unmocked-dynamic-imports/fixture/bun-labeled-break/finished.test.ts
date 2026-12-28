import { mock, test } from "bun:test";
test("break ends before the mock", async () => {
  check: {
    if (process.env.SKIP) break check;
  }
  mock.module("./dep", () => ({ a: 2 }));
  await import("./dep");
});
