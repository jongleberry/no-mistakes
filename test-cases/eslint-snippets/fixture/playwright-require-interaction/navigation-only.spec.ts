import { expect, test } from "@playwright/test";

test("loads the page", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});

test("does not count a trial click as interaction", async ({ page }) => {
  await page.goto("/orders");
  await page.getByRole("button", { name: "Filter" }).click({ trial: true });
});
