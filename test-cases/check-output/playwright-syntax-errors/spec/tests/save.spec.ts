import { test } from "@playwright/test";

const = ;

test("saves the form", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("save").click();
});
