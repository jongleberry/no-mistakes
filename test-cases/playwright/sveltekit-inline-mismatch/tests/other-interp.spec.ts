import { test } from "@playwright/test";
test("other", async ({ page }) => {
  const id = process.env.ID;
  await page.goto(`/other-${id}`);
});
