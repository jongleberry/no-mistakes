import { expect, test } from "@playwright/test";

// no-mistakes-disable-next-line playwright-require-interaction -- this spec only checks the page load
test("loads the page", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});
