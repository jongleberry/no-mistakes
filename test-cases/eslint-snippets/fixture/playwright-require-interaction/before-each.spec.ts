import { expect, test } from "@playwright/test";

test.describe("navigation only", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/");
  });

  test("loads", async ({ page }) => {
    await expect(page).toHaveTitle("Home");
  });
});

test.describe("navigation and click", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/docs");
    await page.getByRole("link", { name: "Docs" }).click();
  });

  test("opens", async ({ page }) => {
    await expect(page).toHaveTitle("Docs");
  });
});
