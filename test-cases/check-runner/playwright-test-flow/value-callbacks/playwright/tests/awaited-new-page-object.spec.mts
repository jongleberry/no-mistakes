import { expect, test } from '../fixtures.mts';
import { CatalogPage } from '../support/catalog-page.mts';

test('awaited new page object keeps support dependency clean', async ({ page }) => {
  const screen = await new CatalogPage(page);
  await screen.open();
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
