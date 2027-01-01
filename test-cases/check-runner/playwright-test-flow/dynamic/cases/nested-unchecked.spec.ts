import { test } from "./fixture";

test.describe("coast", () => {
  async function nested(page) {
    await page.goto("/bay");
  }

  test("nested-unchecked", async ({ page }) => {
    await nested(page);
    await page.getByRole("link").click();
  });
});
