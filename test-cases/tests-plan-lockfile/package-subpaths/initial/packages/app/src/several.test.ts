import { expect, test } from "vitest";
import { string } from "zod/v4-mini";
import { z } from "zod/v4/core";

test("several", async () => {
  const { en } = await import("zod/locales");
  expect([en, string, z]).toHaveLength(3);
});
