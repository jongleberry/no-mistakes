import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare(mode, ...args) {
  args[0].page = await cartPage(args[0].browser)
}
test('juniper', async fixtures => {
  await prepare('live', { ...fixtures }, fixtures)
  await fixtures.page.goto('tools')
})
