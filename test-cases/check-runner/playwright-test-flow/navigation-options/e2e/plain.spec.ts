import { expect, test } from "@playwright/test";

test("plain playwright test exceeds navigation limit", async ({ page }) => {
  await page.goto("/a");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
  await page.goto("/b");
  await expect(page.locator("h1")).toBeVisible();
});

test("plain playwright test hits disallowed target", async ({ page }) => {
  await page.goto("/feed.json");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});

test("plain playwright test stays clean", async ({ page }) => {
  await page.goto("/home");
  await expect(page.locator("h1")).toBeVisible();
  await page.getByRole("button").click();
});
