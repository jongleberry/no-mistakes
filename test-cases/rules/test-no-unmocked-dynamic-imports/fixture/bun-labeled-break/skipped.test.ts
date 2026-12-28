import { mock, test } from "bun:test";
test("break can skip the mock", async () => {
  check: {
    if (process.env.SKIP) break check;
    mock.module("./dep", () => ({ a: 2 }));
  }
  await import("./dep");
});
