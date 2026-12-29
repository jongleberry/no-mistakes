import { test } from '@playwright/test'
import { getOptions } from '../options'

test.use(JSON.parse(process.env.OPTIONS ?? '{}'))
test.describe('cart', () => {
  test.use(getOptions())
  test('tools', async ({ page }) => page.goto('tools'))
})
