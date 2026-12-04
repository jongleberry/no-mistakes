import { test } from "@playwright/test";

test("suppressed locator", ({ page }) => {
  // no-mistakes-disable-next-line playwright-no-voided-locator -- suppression fixture
  void page.getByTestId("next-line");
  page.getByTestId("same-line"); // no-mistakes-disable-line playwright-no-voided-locator -- suppression fixture
});
