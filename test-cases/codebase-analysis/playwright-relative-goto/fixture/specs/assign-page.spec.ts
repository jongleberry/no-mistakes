import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
test('assign a basket page', async fixtures => {
  Object.assign(fixtures, { page: await cartPage(fixtures.browser) })
  await fixtures.page.goto('42')
})
