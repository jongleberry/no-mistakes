import { expect, test } from "vitest";
import { z } from "@fixture/schema";

test("legacy exact", () => {
  expect(z).toBeDefined();
});
