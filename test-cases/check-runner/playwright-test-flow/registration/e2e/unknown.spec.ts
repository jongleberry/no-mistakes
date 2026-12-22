import { test, expect } from "./fixture";
import { expect as other } from "./other";
const verify = Math.random() > 0.5 ? expect : other;

test("catalog unknown preview", async ({ page }) => {
  await page.goto("/start");
  await page.goto("/catalog");
  await verify(page).toHaveURL("/catalog");
});

test("catalog unknown complete", async ({ page }) => {
  await page.goto("/catalog");
  await verify(page).toHaveURL("/catalog");
  await page.getByText("Open").click();
});
