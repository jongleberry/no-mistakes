import { test } from "./forwarding";

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

test("publish through wrapper", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});
