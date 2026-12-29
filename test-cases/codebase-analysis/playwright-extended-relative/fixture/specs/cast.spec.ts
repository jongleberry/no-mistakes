import { test as visit } from '@playwright/test'

visit.use({ baseURL: 'https://example.org/cart/' } as const)
visit('cast', async ({ page }) => page.goto('tools'))
