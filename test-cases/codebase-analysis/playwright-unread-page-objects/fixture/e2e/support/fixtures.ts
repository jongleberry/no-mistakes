import { test as base, type Page } from "@playwright/test";

export const test = base.extend<{ helpPage: Page }>({
  helpPage: async ({ page }, use) => {
    await page.goto("http://localhost:3000/help");
    await use(page);
  },
});
