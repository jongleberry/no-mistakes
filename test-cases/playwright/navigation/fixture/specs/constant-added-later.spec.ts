import { test } from '@playwright/test';

const paths = ['/base'];
paths.push('/more');
paths[2] = '/set';

for (const path of paths) {
  test(`opens ${path}`, async ({ page }) => {
    await page.goto(path);
  });
}
