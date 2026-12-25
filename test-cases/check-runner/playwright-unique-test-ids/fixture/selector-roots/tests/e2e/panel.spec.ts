import { test } from "@playwright/test";

test("opens the panel", async ({ page }) => {
  await page.getByTestId("summary").click();
});
