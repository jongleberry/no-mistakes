import { expect, test } from "@playwright/test";

test("opens the inbox", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading")).toHaveText("Inbox");
});
