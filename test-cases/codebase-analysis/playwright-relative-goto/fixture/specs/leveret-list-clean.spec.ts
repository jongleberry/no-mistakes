import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare(options) {
  options[0].page = await cartPage(options[0].browser)
}
test('leveret', async fixtures => {
  await prepare([{ ...fixtures }, fixtures])
  await fixtures.page.goto('tools')
})
