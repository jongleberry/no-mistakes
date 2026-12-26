import { expect, test } from '../fixtures.mts';
import { maybeLog } from '../helpers/loops.mts';

declare const flag: boolean;

test('helper if keeps branch failure reason', async ({ page }) => {
  await page.goto('/a');
  if (flag) {
    await page.goto('/b');
  }
  await page.goto('/c');
  await maybeLog(page, flag);
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
