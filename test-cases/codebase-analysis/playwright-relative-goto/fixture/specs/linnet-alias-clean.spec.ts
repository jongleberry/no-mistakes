import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare(options) {
  const group = options
  const saved = group.target
  const target = saved
  target.page = await cartPage(target.browser)
}
test('linnet', async fixtures => {
  await prepare({ target: { ...fixtures }, other: fixtures })
  await fixtures.page.goto('tools')
})
