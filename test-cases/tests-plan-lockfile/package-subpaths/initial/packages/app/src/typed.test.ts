import { expect, test } from "vitest";
import type { SchemaString } from "@fixture/schema/v3";

test("typed", () => {
  const schema: SchemaString | undefined = undefined;
  expect(schema).toBeUndefined();
});
