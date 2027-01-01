import { test, expect } from "@playwright/test";
import { visit, desk } from "atlas-tools";

test("missing", async ({ page }) => {
  await visit(page, "/pond");
});
