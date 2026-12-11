import { test } from "@playwright/test";

test("outside the flow include", async ({ page }) => {
  await page.getByTestId("outside").click();
});
