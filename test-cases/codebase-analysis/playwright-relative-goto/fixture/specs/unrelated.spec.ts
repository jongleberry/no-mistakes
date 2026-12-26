import { expect, test } from '@playwright/test'
import { server, handler } from '../server'
import { matchers } from '../matchers'

expect.extend(matchers)
server.use(handler)
const tools = ['tools'].map((path) => path)
server.use(() => tools.length)

test('unrelated option calls', async ({ page: browserPage }) => {
  await browserPage.goto('tools')
})
