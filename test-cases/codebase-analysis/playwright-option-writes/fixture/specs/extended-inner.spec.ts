import { test } from '@playwright/test'
import { extended } from '../fixtures'
import { conditional as options, getOptions } from '../options'

extended.use(options)
test.describe('cart', () => {
  extended.use(getOptions())
  test('tools', async ({ page }) => page.goto('tools'))
})
