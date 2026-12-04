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

test("loads from a spread tag list", { tag: [...tags] }, async ({ page }) => {
  await page.goto("/spread");
  await expect(page).toHaveTitle("Spread");
});

const smoke = { tag: "@smoke" };
const timing = { timeout: 1_000 };

test(
  "keeps a smoke tag when a later spread has no tag",
  { tag: "@smoke", ...timing },
  async ({ page }) => {
    await page.goto("/kept");
    await expect(page).toHaveTitle("Kept");
  },
);

test("keeps a smoke tag spread twice", { ...smoke, ...smoke }, async ({ page }) => {
  await page.goto("/twice");
  await expect(page).toHaveTitle("Twice");
});

test(
  "uses the tag written after a spread",
  { ...{ tag: "@regression" }, tag: "@smoke" },
  async ({ page }) => {
    await page.goto("/final");
    await expect(page).toHaveTitle("Final");
  },
);
