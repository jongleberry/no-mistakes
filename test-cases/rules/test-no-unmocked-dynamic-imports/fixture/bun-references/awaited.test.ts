import { expect, test } from "bun:test";
test("awaited", async () => {
  const barrel = await import("./awaited-barrel");
  expect((await barrel.load()).value).toBe("real");
});
