import { customTest } from "./fixture";
import { inDialog, toolkit } from "./dialog";

customTest.beforeEach(async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
  await inDialog(async (dialog) => dialog.getByText("Publish entry").click());
});

customTest("publish directly", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
  await inDialog(async (dialog) => dialog.getByText("Publish entry").click());
});

toolkit.beforeEach(async (dialog) => {
  await dialog.getByText("Publish entry").click();
});
