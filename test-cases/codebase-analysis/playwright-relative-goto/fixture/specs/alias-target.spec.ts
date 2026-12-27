import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
test('basket alias', async fixtures => {
  let target
  target = fixtures
  target.page = await cartPage(fixtures.browser)
  await fixtures.page.goto('42')
})
