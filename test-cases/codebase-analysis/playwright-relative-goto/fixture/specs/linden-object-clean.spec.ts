import { test } from '@playwright/test'
async function prepare(...{ 0: f }) {
  await f.page.title()
}
test('linden', async fixtures => {
  await prepare(fixtures)
  await fixtures.page.goto('tools')
})
