import { test } from '@playwright/test'
test('original fixture', async fixtures => {
  await fixtures.page.goto('tools')
})
