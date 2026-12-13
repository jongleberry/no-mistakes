import { test } from "@playwright/test";

test("mixed-frame click cannot hide navigation", async ({ page }) => {
  await page.goto("/");
  await page
    .frameLocator("#p")
    .getByText("Save")
    .and(page.frameLocator("iframe#p").getByRole("button"))
    .click();
});

test("a hover preserves both navigation deadlines", async ({ page }) => {
  await page.goto("/first");
  await page.goto("/second");
  await page.getByText("Save").or(page.frameLocator("#panel").getByRole("button")).first().hover();
});
