import { test, expect } from "@playwright/test";
import { navigateTo } from "../nav.mts";
test("local constant", async ({ page }) => {
  const p = "/settings";
  await navigateTo(page, p);
  await expect(page.locator("main")).toBeVisible();
});
