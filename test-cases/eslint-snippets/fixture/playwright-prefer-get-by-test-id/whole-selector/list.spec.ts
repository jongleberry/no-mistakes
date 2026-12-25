import { expect, test } from "@playwright/test";

test("lists open rows", async ({ page }) => {
  await page.goto("/rows");
  await expect(page.locator('[data-testid="list"] > li')).toHaveCount(3);
  await expect(page.locator('[data-testid="row"][data-state="open"]')).toHaveCount(1);
  await expect(page.locator('[data-testid="empty"], [data-testid="list"]')).toBeVisible();
  await expect(page.locator('[data-testid="list"]')).toBeVisible(); // report
});
