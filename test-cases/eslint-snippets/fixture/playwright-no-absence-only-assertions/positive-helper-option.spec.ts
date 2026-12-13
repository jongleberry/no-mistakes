import { expect, test } from "@playwright/test";
import { assertMenuOpen, menuHelpers } from "./helpers";

test("direct helper call counts as positive when configured", async ({ page }) => {
  await page.goto("/posts/1");
  await assertMenuOpen(page);
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("member helper call counts as positive when configured", async ({ page }) => {
  await page.goto("/posts/1");
  await menuHelpers.assertMenuOpen(page);
  await expect(page.getByRole("button", { name: "Delete" })).toBeHidden();
});

test("toPass retry with configured helper counts as positive", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(assertMenuOpen).toPass();
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});
