import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function replace(target) {
  target.page = await cartPage(target.browser)
}
async function prepare(...args) {
  await replace(args[0])
}
test('rest-forward', async fixtures => {
  await prepare(fixtures)
  await fixtures.page.goto('42')
})
