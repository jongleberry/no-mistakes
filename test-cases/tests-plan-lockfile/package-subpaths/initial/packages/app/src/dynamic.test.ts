import { expect, test } from "vitest";

test("dynamic", async () => {
  const { en } = await import("zod/locales");
  expect(en).toBeDefined();
});
