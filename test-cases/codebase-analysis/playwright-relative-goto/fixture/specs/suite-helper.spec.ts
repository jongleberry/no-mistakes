import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { options } from '../options'
import { openTools } from '../navigation'

test.describe('basket', () => {
  cartTest.use(options)
  test('open tools', async ({ page }) => {
    await openTools(page)
  })
})
