import { test } from '@playwright/test'
import { cartPage } from '../cart-page'

test('mixed page origins', async ({ page, browser }) => {
  const selected = process.env.USE_CART ? await cartPage(browser) : page
  await selected.goto('42')
})
