import { expect } from "@playwright/test";
import { test, openHome, assertReady } from "../support/shared";
import { helperTwo } from "../support/other";

test("multi export lookup", async ({ page }) => {
  await openHome(page);
  await helperTwo(page);
  await assertReady(page);
  await expect(page.getByText("ok")).toBeVisible();
});
