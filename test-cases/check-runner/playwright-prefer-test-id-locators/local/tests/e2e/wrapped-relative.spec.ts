import { test } from "@playwright/test";
import { forEachRole, forGroup as step } from "./roles";

test.use(JSON.parse(process.env.PW_OPTIONS!));

forEachRole((role) => {
  test("publish under a relative URL", async ({ page }) => {
    await step("open", async () => {
      await page.goto("publish");
    });
    await page.getByText("Publish entry").click();
  });
});
