import { test as pw } from '@playwright/test'
pw.afterEach(async ({ page }) => page.goto('tools'))
pw('return', async () => {})
