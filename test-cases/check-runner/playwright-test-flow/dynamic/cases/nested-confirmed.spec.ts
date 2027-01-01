import { test } from "./fixture";

test.describe("coast", () => {
  async function nested(page) {
    await page.goto("/bay");
  }

  test("nested-confirmed", async ({ page }) => {
    await nested(page);
    await page.waitForURL("/bay");
    await page.getByRole("link").click();
  });
});
