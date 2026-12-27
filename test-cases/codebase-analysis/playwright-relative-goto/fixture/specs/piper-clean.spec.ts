import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare(target) {
  target.page = await cartPage(target.browser)
}
test('piper', async fixtures => {
  const options = { target: { ...fixtures }, other: fixtures }
  await prepare(options.target)
  await fixtures.page.goto('tools')
})
