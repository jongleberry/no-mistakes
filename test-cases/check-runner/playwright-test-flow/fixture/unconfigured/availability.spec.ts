import { test } from "../support/registrars";

test("checks a spec outside the discovered project directories", async ({ page }) => {
  await page.goto("/status");
});
