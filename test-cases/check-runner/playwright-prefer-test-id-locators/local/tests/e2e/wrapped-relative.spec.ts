import { test } from "@playwright/test";
import { forEachRole } from "./roles";

test.use(JSON.parse(process.env.PW_OPTIONS!));

forEachRole((role) => {
  test("publish under a relative URL", async ({ page }) => {
    await page.goto("publish");
    await page.getByText("Publish entry").click();
  });
});
