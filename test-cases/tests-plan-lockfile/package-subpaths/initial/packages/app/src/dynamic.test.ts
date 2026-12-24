import { expect, test } from "vitest";

test("dynamic", async () => {
  const { en } = await import("@fixture/schema/locales");
  expect(en).toBeDefined();
});
