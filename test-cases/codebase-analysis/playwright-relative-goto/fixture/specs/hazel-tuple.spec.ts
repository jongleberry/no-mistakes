import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare(f) {
  f.page = await cartPage(f.browser)
}
test('hazel', async fixtures => {
  const args = [fixtures] as const
  await prepare(...args)
  await fixtures.page.goto('42')
})
