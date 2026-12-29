import { customTest, test, test as renamed } from "@company/fixtures";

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

customTest.beforeEach(async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

customTest("publish with custom fixture", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});
