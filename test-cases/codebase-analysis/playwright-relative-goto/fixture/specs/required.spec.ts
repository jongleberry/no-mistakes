const { test } = require('@example/fixtures')

test('package require', async ({ page }) => {
  await page.goto('42')
})
