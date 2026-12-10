import { expect, test } from "@playwright/test";

test("checks an intersection after navigation", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("button").and(page.getByText("Refresh"))).toBeVisible();
});

test("checks a union after navigation", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading").or(page.getByText("Orders"))).toBeVisible();
});
