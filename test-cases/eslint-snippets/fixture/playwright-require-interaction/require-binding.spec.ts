const { expect, test } = require("@playwright/test");

test("loads", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});
