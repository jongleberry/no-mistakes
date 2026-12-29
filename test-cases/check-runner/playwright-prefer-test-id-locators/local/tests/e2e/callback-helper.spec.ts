import { test } from "@playwright/test";
import { test as step } from "./callback-helper";

test("publish through helper", async ({ page }) => {
  await step("open", async () => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });
  await page.getByText("Publish entry").click();
});
