import { test } from "@playwright/test";
import { inDialog } from "./dialog";

test("publish from a dialog", async ({ page }) => {
  await page.goto("/");
  await inDialog(async (dialog) => dialog.getByText("Publish entry").click());
});
