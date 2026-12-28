import { test } from '@playwright/test'
import { createCartTest, makeOptions } from '../support'

const cart = createCartTest()
cart.use(makeOptions())
test('tools', async ({ page }) => {
  await page.goto('tools')
  await page.getByText('Export photograph').click()
})
