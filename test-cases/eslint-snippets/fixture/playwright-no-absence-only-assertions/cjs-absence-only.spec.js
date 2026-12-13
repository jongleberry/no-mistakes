const { expect, test } = require("@playwright/test");
const pw = require("@playwright/test");

test("cjs absence only", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});

pw.test("cjs namespace absence only", async ({ page }) => {
  await page.goto("/posts/1");
  await pw.expect(page.getByRole("button", { name: "Edit" })).toBeHidden();
});
