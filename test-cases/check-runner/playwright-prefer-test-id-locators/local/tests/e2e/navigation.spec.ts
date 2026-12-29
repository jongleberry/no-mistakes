import { test } from "@playwright/test";
import { inDialog } from "./dialog";

test("navigate from a dialog", async ({ page }) => {
  await inDialog(async (dialog) => {
    await dialog.getByRole("link").click();
    await page.goto("/");
  });
  await page.getByText("Publish entry").click();
});
