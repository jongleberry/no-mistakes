import { test } from "@playwright/test";

test("checks that a control can be hovered", async ({ page }) => {
  await page.goto("/menu");
  await page.getByRole("button").hover({ trial: true });
});
