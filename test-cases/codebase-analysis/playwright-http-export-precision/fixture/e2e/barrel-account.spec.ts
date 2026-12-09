import { test } from "@playwright/test";

test("barrel-account page", async ({ page }) => {
  await page.goto("/barrel-account");
});
