import { test } from "@playwright/test";
import { expect } from "./fixture";

test("catalog only-expect preview", async ({ page }) => {
  await page.goto("/start");
  await page.goto("/catalog");
  await expect(page).toHaveURL("/catalog");
});

test("catalog only-expect complete", async ({ page }) => {
  await page.goto("/catalog");
  await expect(page).toHaveURL("/catalog");
  await page.getByText("Open").click();
});
