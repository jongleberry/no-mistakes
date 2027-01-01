import { test, expect } from "@playwright/test";
import { visit, desk } from "atlas-tools";

test("unawaited", async ({ page }) => {
  visit(page, "/lake");
});
