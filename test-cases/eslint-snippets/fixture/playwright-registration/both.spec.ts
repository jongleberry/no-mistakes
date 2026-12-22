import { test, expect } from "./fixture";

test("catalog both preview", async ({ page }) => {
  await page.goto("/start");
  await page.goto("/catalog");
  await expect(page).toHaveURL("/catalog");
});

test("catalog both complete", async ({ page }) => {
  await page.goto("/catalog");
  await expect(page).toHaveURL("/catalog");
  await page.getByText("Open").click();
});

test("shortcuts discard", async ({ page }) => {
  await expect(page).toHaveURL("/catalog");
  void page.getByText("Open");
  await page.keyboard.press("Meta+K");
});

test("shortcuts portable", async ({ page }) => {
  await expect(page).toHaveURL("/catalog");
  await page.getByText("Open").click();
  await page.keyboard.press("ControlOrMeta+K");
});
