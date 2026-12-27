import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare(options) {
  options.nested.target.page = await cartPage(options.nested.target.browser)
}
test('leveret', async fixtures => {
  await prepare({ nested: { target: { ...fixtures } } })
  await fixtures.page.goto('tools')
})
