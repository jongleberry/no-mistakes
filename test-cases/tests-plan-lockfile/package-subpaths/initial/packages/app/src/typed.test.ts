import { expect, test } from "vitest";
import type { ZodString } from "zod/v3";

test("typed", () => {
  const schema: ZodString | undefined = undefined;
  expect(schema).toBeUndefined();
});
