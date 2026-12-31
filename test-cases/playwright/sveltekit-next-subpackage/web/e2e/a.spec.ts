import { test } from "@playwright/test";

test("about", async ({ page }) => {
  await page.goto("/about");
});
