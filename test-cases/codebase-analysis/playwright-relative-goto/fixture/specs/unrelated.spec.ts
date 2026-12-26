import { expect, test } from '@playwright/test'
import { server, handler } from '../server'
import { matchers } from '../matchers'

expect.extend(matchers)
server.use(handler)

test('unrelated option calls', async ({ page }) => {
  await page.goto('tools')
})
