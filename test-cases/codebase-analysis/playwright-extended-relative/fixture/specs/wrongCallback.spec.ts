import { test } from '@playwright/test'

test.use({ baseURL: async ({}, use) => { await use(process.env.SITE) } })
test('dynamic callback', async ({ page }) => page.goto('tools'))
