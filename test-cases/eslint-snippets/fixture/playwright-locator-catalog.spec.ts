import { expect, test } from "@playwright/test";

test("locator receivers", async ({ page }) => {
  void page.filter({ visible: true });
  void page.getByText("Preview").filter({ visible: true }).describe("preview");
});

test("locator assertion with a capped timeout", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading").describe("heading")).toBeVisible({ timeout: 20000 });
});

test("locator assertion outside the timeout cap", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading")).toHaveAccessibleName("Preview", { timeout: 20000 });
});
