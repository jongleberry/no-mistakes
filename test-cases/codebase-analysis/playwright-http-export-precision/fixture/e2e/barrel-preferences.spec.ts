import { test } from "@playwright/test";

test("barrel-preferences page", async ({ page }) => {
  await page.goto("/barrel-preferences");
});
