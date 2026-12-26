import { test } from '@playwright/test'
import { cartPage } from '../cart-page'

test('nested page name', async ({ page, browser }) => {
  await page.waitForLoadState('domcontentloaded')
  {
    const page = await cartPage(browser)
    await page.goto('42')
  }
})
