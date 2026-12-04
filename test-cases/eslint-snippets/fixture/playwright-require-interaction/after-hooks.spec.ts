import { expect, test } from "@playwright/test";

test("loads the page", async ({ page }) => {
  await page.goto("/after");
  await expect(page).toHaveTitle("After");
});

test.afterEach(async ({ page }) => {
  await page.getByRole("button", { name: "Close" }).click();
});

test.afterAll(async ({ page }) => {
  await page.keyboard.press("Escape");
});
