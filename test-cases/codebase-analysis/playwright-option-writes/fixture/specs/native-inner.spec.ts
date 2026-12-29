import { test } from '@playwright/test'
import { conditional as options, getOptions } from '../options'

test.use(options)
test.describe('cart', () => {
  test.use(getOptions())
  test('tools', async ({ page }) => page.goto('tools'))
})
