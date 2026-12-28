import { test } from '@playwright/test'
import { cartTest } from '../fixtures'

function getOptions() {
  return { baseURL: 'https://example.org/cart/' }
}

cartTest.use(getOptions())
test('tools', async ({ page }) => page.goto('tools'))
