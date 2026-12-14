import { test, expect } from "@playwright/test";

test("inbox", async ({ page }) => {
  await page.goto("/inbox");
  await expect(page.getByRole("main")).toHaveText("Inbox");
});
