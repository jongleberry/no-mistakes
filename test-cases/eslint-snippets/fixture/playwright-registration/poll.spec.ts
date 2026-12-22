import { test, expect } from "./fixture";

test("catalog poll preview", async ({ page }) => {
  await page.goto("/start");
  await page.goto("/catalog");
  await expect.poll(() => page.url()).toBe("/catalog");
});

test("catalog poll complete", async ({ page }) => {
  await page.goto("/catalog");
  await expect.poll(() => page.url()).toBe("/catalog");
  await expect(page).toHaveURL("/catalog");
  await page.getByText("Open").click();
});
