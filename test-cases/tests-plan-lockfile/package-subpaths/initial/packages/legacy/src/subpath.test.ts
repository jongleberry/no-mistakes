import { expect, test } from "vitest";
import { z } from "@fixture/schema/lib";

test("legacy subpath", () => {
  expect(z).toBeDefined();
});
