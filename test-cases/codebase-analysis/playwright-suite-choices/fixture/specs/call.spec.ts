import { test } from '@playwright/test'

function getOptions() {
  const locale = 'en'
  return { locale }
}
test.use(process.env.CART ? { baseURL: 'https://example.org/cart/' } : getOptions())
test('call', async ({ page }) => page.goto('tools'))
