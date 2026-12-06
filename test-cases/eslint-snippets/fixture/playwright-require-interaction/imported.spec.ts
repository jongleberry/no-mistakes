import { expect, test } from "@playwright/test";
import { clickSave, openHome, pressKeys } from "./screen";

test("navigates in another module", async ({ page }) => {
  await openHome(page);
  await expect(page).toHaveTitle("Home");
});

test("may act in another module", async ({ page }) => {
  await page.goto("/form");
  await clickSave(page);
  await expect(page.getByRole("status")).toBeVisible();
});

test("may act through an imported locator helper", async ({ page }) => {
  await page.goto("/form");
  await clickSave(page.getByRole("button", { name: "Save" }));
});

test("may press through an imported keyboard helper", async ({ page }) => {
  await page.goto("/search");
  await pressKeys(page.keyboard);
});

test("may press through an imported wrapped keyboard helper", async ({ page }) => {
  await page.goto("/search");
  await pressKeys({ keyboard: page.keyboard });
});

test("may move through an imported array mouse helper", async ({ page }) => {
  await page.goto("/canvas");
  await pressKeys([page.mouse]);
});

test.describe("imported setup hook", () => {
  test.beforeEach(clickSave);

  test("may act through an imported beforeEach hook", async ({ page }) => {
    await page.goto("/form");
  });
});
