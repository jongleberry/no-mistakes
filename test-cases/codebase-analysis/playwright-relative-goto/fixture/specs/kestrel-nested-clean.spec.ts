import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare({ nested: { value: target } }) {
  target.page = await cartPage(target.browser)
}
test('kestrel', async fixtures => {
  const options = { nested: { value: { ...fixtures } } }
  await prepare(options)
  await fixtures.page.goto('tools')
})
