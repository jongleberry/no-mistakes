import { expect, test } from "@playwright/test";

test("login", async ({ page }) => {
  await page.goto("/");
  await page.goto("/terms");
  await page.goto("https://shop.example.com/login");
  await expect(page).toHaveURL("https://docs.example.com/");
});
