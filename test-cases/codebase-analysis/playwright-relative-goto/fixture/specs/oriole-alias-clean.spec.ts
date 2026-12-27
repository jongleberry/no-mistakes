import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare(options) {
  const { target: selected } = options
  const target = selected
  target.page = await cartPage(target.browser)
}
test('oriole', async fixtures => {
  await prepare({ target: { ...fixtures }, other: fixtures })
  await fixtures.page.goto('tools')
})
