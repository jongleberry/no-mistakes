import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
const helper = async f => {
  f.page = await cartPage(f.browser)
}
const prepare = helper
test('birch', async fixtures => {
  await prepare(fixtures)
  await fixtures.page.goto('42')
})
