import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function replace(target) {
  target.page = await cartPage(target.browser)
}
async function prepare(options) {
  await replace(options.target)
}
test('quill', async fixtures => {
  await prepare({ target: { ...fixtures }, other: fixtures })
  await fixtures.page.goto('tools')
})
