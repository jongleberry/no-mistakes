import { test as pw } from '@playwright/test'
pw.skip('unused bench', async ({ page }) => page.goto('tools'))
