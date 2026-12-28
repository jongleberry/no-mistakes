import * as pw from '@playwright/test'
pw.test.use(JSON.parse(process.env.OPTIONS))

pw.test('tools', async ({ page }) => page.goto('tools'))
