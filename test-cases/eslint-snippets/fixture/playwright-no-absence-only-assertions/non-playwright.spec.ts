import { expect, test } from "vitest";

test("non-playwright test stays quiet", async () => {
  expect([]).toHaveCount(0);
});
