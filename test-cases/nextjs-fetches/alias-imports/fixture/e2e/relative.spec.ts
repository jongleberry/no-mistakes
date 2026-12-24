import { test } from "@playwright/test";

test("relative", async ({ page }) => {
  await page.goto("/relative");
});
