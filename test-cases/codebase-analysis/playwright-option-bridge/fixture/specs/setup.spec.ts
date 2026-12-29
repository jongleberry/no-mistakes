import { test } from '../shared';

test('setup', async ({ page }) => {
  await page.goto('tools');
});
