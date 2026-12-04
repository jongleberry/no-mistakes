import { expect, test } from "@playwright/test";

function remember(callback) {
  return callback;
}

test("stores a click it never runs", async ({ page }) => {
  await page.goto("/");
  remember(() => page.getByRole("button", { name: "Save" }).click());
  await expect(page).toHaveTitle("Home");
});
