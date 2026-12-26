import base from '@example/fixtures'

let alias = base
const test = alias
if (process.env.USE_ALIAS) alias = test

test('aliased registration', async ({ page }) => {
  await page.goto('42')
})
