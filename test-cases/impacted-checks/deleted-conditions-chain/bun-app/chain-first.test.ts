import { value } from "@fixture/kit";
import { test } from "vitest";

test("chain first reads the conditional export", () => {
  if (!value) throw new Error("missing value");
});
