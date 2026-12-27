import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare(options) {
  const target = options.target
  target.page = await cartPage(target.browser)
}
test('linnet', async fixtures => {
  await prepare({ target: { ...fixtures }, other: fixtures })
  await fixtures.page.goto('tools')
})
