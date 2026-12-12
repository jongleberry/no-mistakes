import { test } from "@playwright/test";
import { title } from "../src/title";
test(title, async ({ page }) => {
  await page.goto("/orders");
});
