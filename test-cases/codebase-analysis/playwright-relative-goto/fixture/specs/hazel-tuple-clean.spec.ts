import { test } from '@playwright/test'
async function prepare(f) {
  await f.page.title()
}
test('hazel', async fixtures => {
  const args = [fixtures] as const
  await prepare(...args)
  await fixtures.page.goto('tools')
})
