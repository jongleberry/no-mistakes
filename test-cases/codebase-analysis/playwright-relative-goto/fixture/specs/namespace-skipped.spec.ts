import * as pw from '@playwright/test'
pw.test.skip('do not open tools', async ({ page }) => page.goto('tools'))
