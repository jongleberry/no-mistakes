import { test as visit } from '@playwright/test'

const options = { baseURL: 'https://example.org/cart/' }
visit.use(options)
visit('constant', async ({ page }) => page.goto('tools'))
