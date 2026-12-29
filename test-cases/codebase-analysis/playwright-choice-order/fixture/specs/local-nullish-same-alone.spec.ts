import { test } from '@playwright/test'
const same = { baseURL: 'https://example.org/photo/' }
const peer = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...((flag ? same : undefined) ?? peer) })
test('local-nullish-same-alone', async ({ page }) => page.goto('tools'))
