import { test } from '@playwright/test'
import { cartPage } from '../cart-page'

test('reassigned page', async ({ page, browser }) => {
  page = await cartPage(browser)
  await page.goto('42')
})
