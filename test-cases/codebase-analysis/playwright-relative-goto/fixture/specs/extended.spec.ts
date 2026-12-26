import { test as base } from '@playwright/test'

const test = base.extend({ baseURL: 'https://example.org/cart/' })

test('extended', async ({ page }) => {
  await page.goto('42')
})
