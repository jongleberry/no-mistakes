import { expect as check } from "@playwright/test";
import { test } from "./fixture";

test("catalog soft preview", async ({ page }) => {
  await page.goto("/start");
  await page.goto("/catalog");
  await check.soft(page).toHaveURL("/catalog");
});

test("catalog soft complete", async ({ page }) => {
  await page.goto("/catalog");
  await check.soft(page).toHaveURL("/catalog");
  await page.getByText("Open").click();
});
