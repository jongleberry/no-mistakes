import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByTestId("spinner")).toBeHidden();
});

test("top-level test with no body assertions inherits top-level beforeEach absence", async ({
  page,
}) => {
  await page.getByRole("button", { name: "Refresh" }).click();
});

test("top-level test with positive body assertion stays quiet", async ({ page }) => {
  await expect(page.getByRole("heading")).toBeVisible();
});
