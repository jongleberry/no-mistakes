import { test } from '@playwright/test'

test('context', async ({ browser }) => {
  const context = await browser.newContext({ baseURL: 'https://example.org/cart/' })
  const page = await context.newPage()
  await page.goto('42')
  await context.close()
})
