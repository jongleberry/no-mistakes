import { test as visit } from '@playwright/test'

visit.use({ baseURL: async ({}, use) => { await use('https://example.org/cart/') } })
visit('callback', async ({ page }) => page.goto('tools'))
