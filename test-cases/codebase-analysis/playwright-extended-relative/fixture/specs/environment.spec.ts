import { test as visit } from '@playwright/test'

visit.use({ baseURL: process.env.SITE ?? 'https://example.org/cart/' })
visit('environment', async ({ page }) => page.goto('tools'))
