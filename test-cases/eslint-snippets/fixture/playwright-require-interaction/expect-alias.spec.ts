import { expect as pwExpect, test } from "@playwright/test";

test("loads", async ({ page }) => {
  await page.goto("/");
  await pwExpect(page).toHaveTitle("Home");
});
