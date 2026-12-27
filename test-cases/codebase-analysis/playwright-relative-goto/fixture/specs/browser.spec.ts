import { test } from '@playwright/test'

test('browser', async ({ browser }) => {
  const page = await browser.newPage({ baseURL: 'https://example.org/cart/' })
  await page.goto('42')
  await page.close()
})
