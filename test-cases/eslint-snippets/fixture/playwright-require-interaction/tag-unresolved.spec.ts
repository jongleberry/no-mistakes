import { expect, test } from "@playwright/test";

let tags = ["@smoke"];

test("does not follow a let tag list", { tag: tags }, async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});

const slow = ["@slow"];

test("does not opt out of a different const tag", { tag: slow }, async ({ page }) => {
  await page.goto("/slow");
  await expect(page).toHaveTitle("Slow");
});
