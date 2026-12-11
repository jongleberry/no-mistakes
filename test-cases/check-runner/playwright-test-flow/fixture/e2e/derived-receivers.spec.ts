import { test } from "../support/registrars";
import { DynamicHeading, StartNavigation } from "../support/start-navigation";

test("navigates through the main frame", async ({ page }) => {
  await page.mainFrame().goto("/orders");
});

test("starts navigation in the page-object constructor", ({ page }) => {
  new StartNavigation(page);
});

test("marks a call in locator options as incomplete", ({ page }) => {
  new DynamicHeading(page);
});
