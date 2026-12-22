import { test } from "./fixture";
import { expect } from "./other";

test("catalog other preview", async ({ page }) => {
  await page.goto("/start");
  await page.goto("/catalog");
  await expect(page).toHaveURL("/catalog");
});

test("catalog other complete", async ({ page }) => {
  await page.goto("/catalog");
  await expect(page).toHaveURL("/catalog");
  await page.getByText("Open").click();
});
