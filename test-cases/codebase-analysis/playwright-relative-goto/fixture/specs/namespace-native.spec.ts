import * as pw from '@playwright/test'
pw.test('open tools', async ({ page }) => page.goto('tools'))
