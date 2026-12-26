import { test } from '@playwright/test'
import { cartPage } from '../cart-page'

test('helper created page', async ({ browser }) => {
  const page = await cartPage(browser)
  await page.goto('42')
  await page.close()
})
