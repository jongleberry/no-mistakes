import { test } from '@playwright/test'
import { cartTest } from '../fixtures'

function getOptions() {
  if (process.env.CART) return { baseURL: 'https://example.org/cart/' }
  return {}
}

cartTest.use(getOptions())
test('tools', async ({ page }) => page.goto('tools'))
