import { expect, test } from "vitest";
import { string } from "@fixture/schema/v4-mini";
import { z } from "@fixture/schema/v4/core";

test("several", async () => {
  const { en } = await import("@fixture/schema/locales");
  expect([en, string, z]).toHaveLength(3);
});
