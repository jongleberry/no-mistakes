import { customTest } from "./fixture";
import { forEachRole } from "./roles";

forEachRole((role) => {
  customTest.beforeEach(async ({ page }) => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });

  customTest("publish as editor", async ({ page }) => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });
});
