import { test } from "@playwright/test";

test("post type page", async ({ page }) => {
  await page.goto("/post-type");
});
