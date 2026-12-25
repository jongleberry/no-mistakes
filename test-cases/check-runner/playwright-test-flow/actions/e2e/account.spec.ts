import { expect } from "@playwright/test";
import { test } from "../support";

test("opens the account menu on hover", async ({ page }) => {
  await page.goto("/account");
  await page.getByRole("button", { name: "Account" }).hover();
  await expect(page.getByRole("menu")).toBeVisible();
});

test("hovers by selector", async ({ page }) => {
  await page.goto("/account");
  await page.hover("#account", { timeout: 5_000 });
  await expect(page.getByRole("menu")).toBeVisible();
});

test("clears the search", async ({ page }) => {
  await page.goto("/orders?q=late");
  await page.getByRole("searchbox").clear();
  await expect(page.getByRole("row")).toHaveCount(3);
});

test("turns on alerts", async ({ page }) => {
  await page.goto("/settings");
  await page.getByRole("checkbox", { name: "Alerts" }).setChecked(true);
  await expect(page.getByText("Saved")).toBeVisible();
});
