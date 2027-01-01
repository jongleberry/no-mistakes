import { test, expect } from "@playwright/test";
import { visit, desk } from "atlas-tools";

test("callback", async ({ page }) => {
  await visit(page, "/lake", () => page.reload());
});
