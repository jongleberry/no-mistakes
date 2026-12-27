import { test as base } from '@playwright/test'
import { cartPage } from '../cart-page'

const test = base.extend({
  page: async ({ browser }, use) => use(await cartPage(browser)),
})

test('custom page fixture', async ({ page }) => {
  await page.goto('42')
})
