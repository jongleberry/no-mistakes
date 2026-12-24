import { test } from '@playwright/test';
import type { Page } from '@playwright/test';

const shared = {
  root: '/docs',
  async openRoot(page: Page) {
    await page.goto(this.root);
  },
};

const docs = {
  ...shared,
  get guide() {
    return '/docs/guide';
  },
  set theme(value: string) {
    document.title = value;
  },
  async openGuide(page: Page) {
    await page.goto(this.guide);
  },
};

test('opens the guide', async ({ page }) => {
  await docs.openRoot(page);
  await docs.openGuide(page);
});
