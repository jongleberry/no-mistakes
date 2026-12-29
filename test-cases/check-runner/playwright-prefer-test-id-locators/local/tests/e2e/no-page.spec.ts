import { customTest } from "./dialog-fixture";

customTest.beforeEach(async ({ page }) => {
  await page.goto("/");
});

customTest("publish through a dialog", async ({ dialog }) => {
  await dialog.getByText("Publish entry").click();
});
