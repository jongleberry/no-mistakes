import { test as visit } from '@playwright/test'

const baseURL = 'https://example.org/cart/'
visit.use({ baseURL })
visit('string', async ({ page }) => page.goto('tools'))
