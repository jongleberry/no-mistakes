import { expect, test } from '@playwright/test'

test('tile', async ({ page }) => {
  await expect(page.getByTestId('tile')).toBeVisible()
})
