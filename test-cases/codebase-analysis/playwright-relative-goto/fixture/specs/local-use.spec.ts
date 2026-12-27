import { test } from '@playwright/test'

const local = test
const alias = local
alias.use({ baseURL: 'https://example.org/cart/' })

test('aliased options', async ({ page }) => {
  await page.goto('42')
})
