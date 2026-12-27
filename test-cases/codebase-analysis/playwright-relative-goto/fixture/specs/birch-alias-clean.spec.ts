import { test } from '@playwright/test'
const helper = async f => {
  await f.page.title()
}
const prepare = helper
test('birch', async fixtures => {
  await prepare(fixtures)
  await fixtures.page.goto('tools')
})
