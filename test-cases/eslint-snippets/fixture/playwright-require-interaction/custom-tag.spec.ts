import { expect, test } from "@playwright/test";

test("status @audit", async ({ page }) => {
  await page.goto("/status");
  await expect(page).toHaveTitle("Status");
});

test.describe("audited", { tag: "@audit" }, () => {
  test("details", async ({ page }) => {
    await page.goto("/status/details");
    await expect(page.getByRole("heading")).toBeVisible();
  });
});
