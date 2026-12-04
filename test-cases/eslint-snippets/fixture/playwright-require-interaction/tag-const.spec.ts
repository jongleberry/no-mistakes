import { expect, test } from "@playwright/test";

const details = { tag: "@smoke" };
const tags = ["@smoke"];

test("loads from a const options object", details, async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});

test("loads from a const tag list", { tag: tags }, async ({ page }) => {
  await page.goto("/reports");
  await expect(page).toHaveTitle("Reports");
});
