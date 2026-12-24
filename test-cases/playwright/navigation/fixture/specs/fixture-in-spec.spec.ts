import { test as base } from '@playwright/test';

const test = base.extend<{ archive: () => Promise<void> }>({
  archive: async ({ page }, use) => {
    await use(async () => {
      await page.goto('/archive');
    });
  },
});

test('opens the archive', async ({ archive }) => {
  await archive();
});
