import test from '@example/fixtures'

test.only('external only', async ({ page }) => {
  await page.goto('42')
})
