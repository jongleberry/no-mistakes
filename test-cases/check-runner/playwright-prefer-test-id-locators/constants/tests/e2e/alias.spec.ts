import { test as it } from "@playwright/test";

it("submit", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Save" }).click();
});
