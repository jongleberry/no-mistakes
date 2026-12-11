import { expect, test } from "@playwright/test";

test.describe("editing an order", () => {
  test.beforeEach(async ({ page }) => {
    await page.getByRole("button", { name: "Create" }).click();
  });

  test("opens the edited order", async ({ page }) => {
    await page.goto("/orders");
    await expect(page.getByRole("heading")).toBeVisible();
  });
});

test("reports a missing action outside that suite", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toBeVisible();
});
