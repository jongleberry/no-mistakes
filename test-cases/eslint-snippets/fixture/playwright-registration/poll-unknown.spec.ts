import { inspect } from "./probe";
import { test, expect } from "./fixture";

test("catalog soft preview", async ({ page }) => {
  await page.goto("/start");
  await page.goto("/catalog");
  await expect.poll(() => inspect(page)).toBe("/catalog");
});

test("catalog soft complete", async ({ page }) => {
  await page.goto("/catalog");
  await expect.poll(() => inspect(page)).toBe("/catalog");
  await page.getByText("Open").click();
});
