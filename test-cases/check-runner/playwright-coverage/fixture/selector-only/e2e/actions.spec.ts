import { expect, test } from "@playwright/test";

test("pin action", async ({ page }) => {
  await page.setContent('<button data-testid="pin">Pin</button><button data-testid="archive">Archive</button>');
  await expect(page.getByTestId("pin")).toBeVisible();
});
