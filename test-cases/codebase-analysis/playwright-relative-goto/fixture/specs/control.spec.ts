import { expect, test } from '@playwright/test'

test('control', async ({ page }) => {
  await page.goto('https://elsewhere.org/photo/42')
  await expect(page).toHaveURL('42')
  await page.waitForURL('43')
})
