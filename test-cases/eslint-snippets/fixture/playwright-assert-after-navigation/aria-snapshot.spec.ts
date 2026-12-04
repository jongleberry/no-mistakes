import { expect, test } from "@playwright/test";

test("checks the page ARIA snapshot after navigation", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toMatchAriaSnapshot("- heading: Orders");
});

test("checks a locator ARIA snapshot after navigation", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("main")).toMatchAriaSnapshot("- heading: Orders");
});
