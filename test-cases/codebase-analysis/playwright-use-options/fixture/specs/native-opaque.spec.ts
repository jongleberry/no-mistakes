import { test } from '@playwright/test'
test.use(JSON.parse(process.env.OPTIONS))

test('tools', async ({ page }) => page.goto('tools'))
