import { expect, test } from "@playwright/test";

test("shows the inbox title", async ({ page }) => {
  await expect(page.getByTestId("inbox-title")).toHaveText("Inbox");
});
