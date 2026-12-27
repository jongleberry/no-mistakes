import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare({ ...options }) {
  options.target.page = await cartPage(options.target.browser)
}
test('quill', async fixtures => {
  await prepare({ target: { ...fixtures }, other: fixtures })
  await fixtures.page.goto('tools')
})
