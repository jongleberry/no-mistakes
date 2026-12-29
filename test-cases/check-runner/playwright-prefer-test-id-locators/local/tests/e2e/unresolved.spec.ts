import { test, test as renamed } from "@company/fixtures";

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

test("publish from package", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

renamed("publish with alias", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});
