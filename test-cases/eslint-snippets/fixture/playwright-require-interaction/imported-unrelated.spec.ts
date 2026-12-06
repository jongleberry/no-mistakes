import { expect, test } from "@playwright/test";
import { formatTitle } from "./format";

test("formats a title", async ({ page }) => {
  await page.goto("/format");
  formatTitle("Home");
  await expect(page).toHaveTitle("Home");
});
