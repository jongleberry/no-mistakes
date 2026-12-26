import { expect } from "@playwright/test";
import { test } from "./kit";

test("unchecked", async ({ page }) => {
  await page.goto("/roost");
});

test("checked", async ({ page }) => {
  await page.goto("/roost");
  await expect(page.getByRole("button")).toBeVisible();
  await page.getByRole("button").click();
});
