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
