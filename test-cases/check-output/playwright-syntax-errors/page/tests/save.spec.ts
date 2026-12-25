import { test } from "@playwright/test";

test("saves the form", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("save").click();
});
