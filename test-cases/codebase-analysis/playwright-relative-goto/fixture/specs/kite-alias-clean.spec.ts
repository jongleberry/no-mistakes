import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare({ target }) {
  target.page = await cartPage(target.browser)
}
test('kite', async fixtures => {
  const args = [{ target: { ...fixtures }, other: fixtures }] as const
  const alias = args
  await prepare(...alias)
  await fixtures.page.goto('tools')
})
