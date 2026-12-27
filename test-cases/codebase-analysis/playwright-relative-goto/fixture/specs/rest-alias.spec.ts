import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare(...args) {
  const target = args[0]
  target.page = await cartPage(target.browser)
}
test('rest-alias', async fixtures => {
  await prepare(fixtures)
  await fixtures.page.goto('42')
})
