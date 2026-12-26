import base from '@example/fixtures'

const test = base.extend({ baseURL: 'https://example.org/cart/' })

test('locally extended default', async ({ page }) => {
  await page.goto('42')
})
