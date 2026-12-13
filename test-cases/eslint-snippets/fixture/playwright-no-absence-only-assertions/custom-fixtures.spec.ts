import { expect, test } from "./fixtures";

test("custom fixture absence only", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

test("custom fixture positive plus absence", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("heading")).toBeVisible();
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});
