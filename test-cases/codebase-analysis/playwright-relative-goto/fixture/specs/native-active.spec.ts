import { test as pw } from '@playwright/test'
pw('bench', async ({ page }) => page.goto('tools'))
