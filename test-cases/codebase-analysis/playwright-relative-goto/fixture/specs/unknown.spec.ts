import { test } from '@playwright/test'

test.use(JSON.parse(process.env.PW_OPTIONS!))

test('unknown options', async ({ page }) => {
  await page.goto('42')
})
