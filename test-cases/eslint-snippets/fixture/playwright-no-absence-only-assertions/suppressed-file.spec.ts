// no-mistakes-disable-file playwright-no-absence-only-assertions -- suppression fixture
import { expect, test } from "@playwright/test";

test("suppressed file", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});
