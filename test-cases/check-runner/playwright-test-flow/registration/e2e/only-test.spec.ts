import { test } from "./fixture";
import { expect } from "@playwright/test";

test("catalog only-test preview", async ({ page }) => {
  await page.goto("/start");
  await page.goto("/catalog");
  await expect(page).toHaveURL("/catalog");
});

test("catalog only-test complete", async ({ page }) => {
  await page.goto("/catalog");
  await expect(page).toHaveURL("/catalog");
  await page.getByText("Open").click();
});
