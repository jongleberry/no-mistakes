import { test } from "@playwright/test";

test("discarded save locator", ({ page }) => {
  void page.getByTestId("save");
});
