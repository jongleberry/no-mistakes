import { test } from '../fixtures'
import { test as base } from '@playwright/test'

base.describe.configure({ mode: 'parallel' })

test('imported base', async ({ page }) => {
  await page.goto('42')
})
