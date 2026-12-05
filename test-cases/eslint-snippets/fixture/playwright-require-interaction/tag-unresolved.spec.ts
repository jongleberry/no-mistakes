import { expect, test } from "@playwright/test";

let tags = ["@smoke"];

test("does not follow a let tag list", { tag: tags }, async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle("Home");
});

test("does not follow a spread of a let tag list", { tag: [...tags] }, async ({ page }) => {
  await page.goto("/spread");
  await expect(page).toHaveTitle("Spread");
});

const slow = ["@slow"];

test("does not opt out of a different const tag", { tag: slow }, async ({ page }) => {
  await page.goto("/slow");
  await expect(page).toHaveTitle("Slow");
});

test(
  "does not keep a tag overwritten by a spread",
  { tag: "@smoke", ...{ tag: "@regression" } },
  async ({ page }) => {
    await page.goto("/replaced");
    await expect(page).toHaveTitle("Replaced");
  },
);
