import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare(...args) {
  args[0].page = await cartPage(args[0].browser)
}
test('juniper', async fixtures => {
  await prepare({ ...fixtures }, fixtures)
  await fixtures.page.goto('tools')
})
