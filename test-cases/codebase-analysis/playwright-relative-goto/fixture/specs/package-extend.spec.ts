import { test as base } from '@example/fixtures'

const test = base.extend({ baseURL: 'https://example.org/cart/' })

test('package extend', async ({ page }) => {
  await page.goto('42')
})
