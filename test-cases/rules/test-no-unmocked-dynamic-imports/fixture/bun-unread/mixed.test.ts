import { mock, test } from "bun:test";
test("both sides", async () => {
  await import("./a");
  mock.module(process.env.TARGET!, () => ({ a: 2 }));
  await import("./b");
});
test("sibling", () => import("./b"));
