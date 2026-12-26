import test from '@example/fixtures'

test('external default', async ({ page }) => {
  await page.goto('42')
})
