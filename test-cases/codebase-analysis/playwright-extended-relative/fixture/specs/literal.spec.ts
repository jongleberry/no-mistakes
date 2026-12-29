import { test as visit } from '@playwright/test'

visit.use({ baseURL: 'https://example.org/cart/' })
visit('literal', async ({ page }) => page.goto('tools'))
