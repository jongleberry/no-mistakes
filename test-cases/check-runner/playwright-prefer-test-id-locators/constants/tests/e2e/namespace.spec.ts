import * as pw from "@playwright/test";

pw.test("submit", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Save" }).click();
});
