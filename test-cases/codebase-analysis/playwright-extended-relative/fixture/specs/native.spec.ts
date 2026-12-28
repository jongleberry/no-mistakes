import { test as visit } from '@playwright/test'

visit('native', async ({ page }) => page.goto('tools'))
