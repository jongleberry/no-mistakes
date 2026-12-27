import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare(...{ 0: f }) {
  f.page = await cartPage(f.browser)
}
test('linden', async fixtures => {
  await prepare(fixtures)
  await fixtures.page.goto('42')
})
