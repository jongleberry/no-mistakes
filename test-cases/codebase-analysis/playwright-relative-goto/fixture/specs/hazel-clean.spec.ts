import { test } from '@playwright/test'
async function prepare(f) {
  await f.page.title()
}
test('hazel', async fixtures => {
  await prepare(...[fixtures])
  await fixtures.page.goto('tools')
})
