import { expect, test } from '../fixtures.mts';
import { Screen } from '../support/screen.mts';

test('logged page object', async ({ page }) => {
  await page.goto('/catalog');
  console.log(await new Screen(page).label());
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
