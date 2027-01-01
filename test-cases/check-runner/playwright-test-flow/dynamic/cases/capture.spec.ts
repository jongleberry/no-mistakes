import { test } from "./fixture";

test.describe("closure", () => {
  const action = choose();

  async function nested(page) {
    await action(page);
  }

  test("capture", async ({ page }) => {
    await nested(page);
  });
});
