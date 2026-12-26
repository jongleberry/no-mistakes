import { test } from '@playwright/test'
import { test as cartTest } from '../fixtures'

test.describe.configure({ mode: 'parallel' })

function register(test: typeof cartTest) {
  const alias = test
  alias('shadowed receiver', async ({ page }) => {
    await page.goto('42')
  })
}

register(cartTest)
