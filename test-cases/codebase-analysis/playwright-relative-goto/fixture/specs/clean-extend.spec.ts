import { test as base } from '@playwright/test'

const test = base.extend({ theme: 'light' })

test('extend with unrelated fixtures', async ({ page }) => {
  await page.goto('tools')
})
