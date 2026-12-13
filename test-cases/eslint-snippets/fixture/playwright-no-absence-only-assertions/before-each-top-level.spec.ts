import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("menu")).toBeVisible();
});

test("top-level hook proves menu rendered before absence check", async ({ page }) => {
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test.describe("nested suite inherits top-level beforeEach", () => {
  test("nested absence check is allowed", async ({ page }) => {
    await expect(page.getByRole("button", { name: "Edit" })).toBeHidden();
  });
});
