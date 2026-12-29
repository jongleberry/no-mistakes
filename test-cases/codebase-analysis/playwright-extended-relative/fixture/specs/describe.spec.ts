import { test as visit } from '@playwright/test'

visit.describe('override', () => {
  visit.use({ baseURL: 'https://example.org/cart/' })
  visit('describe', async ({ page }) => page.goto('tools'))
})
visit('sibling', async ({ page }) => page.goto('tools'))
