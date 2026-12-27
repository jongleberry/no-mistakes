import { test } from '@playwright/test'
test('attach a label', async fixtures => {
  Object.assign(fixtures, { label: 'pear' })
  await fixtures.page.goto('tools')
})
