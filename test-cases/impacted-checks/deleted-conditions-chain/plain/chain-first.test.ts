import { value } from "@fixture/kit";
import { test } from "vitest";

test("plain chain first reads the default export", () => {
  if (!value) throw new Error("missing value");
});
