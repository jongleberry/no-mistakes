import { expect, test as base } from "@playwright/test";

const test = base.extend({});

test("loads", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});
