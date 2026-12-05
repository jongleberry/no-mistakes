import { expect, test } from "@playwright/test";

test.describe("prepared", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/docs");
    await page.getByRole("link", { name: "Docs" }).click();
  });

  test("opens", async ({ page }) => {
    await expect(page).toHaveTitle("Docs");
  });
});
