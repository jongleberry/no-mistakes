import { expect } from "@playwright/test";
import { test } from "../support/registrars";

test("opens the list", async ({ page }) => {
  await page.goto("/items");
  await expect(page).toHaveURL("/items");
  await page.getByRole("button", { name: "Filter" }).click();
});

test("opens the summary", async ({ page }) => {
  await page.goto("/summary");
  await expect(page).toHaveURL("/summary");
  await page.getByRole("button", { name: "Refresh" }).click();
});
