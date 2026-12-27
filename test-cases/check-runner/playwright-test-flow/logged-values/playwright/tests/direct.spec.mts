import { expect, test } from '../fixtures.mts';
import { readLabel } from '../support/direct.mts';

test('logged import', async ({ page }) => {
  await page.goto('/catalog');
  console.log(await readLabel(page));
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
