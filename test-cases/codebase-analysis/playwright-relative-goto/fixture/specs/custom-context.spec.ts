import { test as base } from '@playwright/test'
import { cartPage } from '../cart-page'

const test = base.extend({
  context: async ({ browser }, use) => use((await cartPage(browser)).context()),
})

test('custom context fixture', async ({ page }) => {
  await page.goto('42')
})
