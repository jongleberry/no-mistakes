import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare({ target }) {
  target.page = await cartPage(target.browser)
}
test('kite', async fixtures => {
  await prepare(...[{ target: { ...fixtures }, other: fixtures }])
  await fixtures.page.goto('tools')
})
