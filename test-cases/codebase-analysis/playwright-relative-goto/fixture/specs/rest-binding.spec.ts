import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare(...args) {
  const [target] = args
  target.page = await cartPage(target.browser)
}
test('rest-binding', async fixtures => {
  await prepare(fixtures)
  await fixtures.page.goto('42')
})
