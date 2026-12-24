import { expect, test } from "vitest";
import { z } from "@fixture/schema/v4/core";

test("direct", () => {
  expect(z).toBeDefined();
});
