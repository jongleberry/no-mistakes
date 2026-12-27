import { test } from '@playwright/test'
import { cartPage } from '../cart-page'
async function prepare([, ...targets]) {
  targets[0].page = await cartPage(targets[0].browser)
}
test('batch-clean', async fixtures => {
  await prepare([fixtures, { ...fixtures }])
  await fixtures.page.goto('tools')
})
