import * as fixtures from '@example/fixtures'

fixtures.test('external namespace', async ({ page }) => {
  await page.goto('42')
})
