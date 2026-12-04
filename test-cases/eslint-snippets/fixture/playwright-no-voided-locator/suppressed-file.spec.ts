// no-mistakes-disable-file playwright-no-voided-locator -- suppression fixture
import { test } from "@playwright/test";

test("suppressed locator", ({ page }) => {
  void page.getByTestId("file");
});
