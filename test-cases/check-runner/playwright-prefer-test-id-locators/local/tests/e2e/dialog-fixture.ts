import { test, type Locator } from "@playwright/test";

export const customTest = test.extend<{ dialog: Locator }>({
  dialog: async ({ page }, use) => {
    await use(page.getByRole("dialog"));
  },
});
