import { test } from "@playwright/test";

test("unresolved page", async ({ page }) => {
  await page.goto("/unresolved");
});
