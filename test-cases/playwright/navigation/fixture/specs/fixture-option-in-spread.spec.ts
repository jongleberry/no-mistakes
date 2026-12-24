import { test as base } from '@playwright/test';

const test = base.extend<{ startPath: string; started: void }>({
  startPath: ['/start', { option: true }],
  started: async ({ page, startPath }, use) => {
    await page.goto(startPath);
    await use();
  },
});
const defaults = { startPath: '/start/shared' };

test.use({ ...defaults });

test('starts', async ({ started }) => {
  await test.step('wait', async () => {});
});
