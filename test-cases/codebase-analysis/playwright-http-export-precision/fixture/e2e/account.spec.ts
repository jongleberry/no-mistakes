import { test } from "@playwright/test";

test("account page", async ({ page }) => {
  await page.goto("/account");
});
