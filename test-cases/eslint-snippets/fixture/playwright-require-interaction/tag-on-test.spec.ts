import { expect, test } from "@playwright/test";

test("home @smoke", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});

test("reports with the tag option", { tag: "@smoke" }, async ({ page }) => {
  await page.goto("/reports");
  await expect(page).toHaveTitle("Reports");
});

test("reports with a tag list", { tag: ["@slow", "@smoke"] }, async ({ page }) => {
  await page.goto("/slow");
  await expect(page).toHaveTitle("Slow");
});
