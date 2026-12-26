import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
test('replaced fixture', async fixtures => {
  fixtures.page = await cartPage(fixtures.browser)
  await fixtures.page.goto('42')
})
