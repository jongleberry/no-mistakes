import { test } from "@playwright/test";
import { destination } from "../src/path";
test("orders", async ({ page }) => {
  await page.goto(destination);
});
