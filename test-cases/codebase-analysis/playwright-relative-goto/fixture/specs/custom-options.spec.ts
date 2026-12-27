import { test as base } from '@playwright/test'

const alias = base
alias.use({ contextOptions: { baseURL: 'https://example.org/cart/' } })

alias('context options override', async ({ page }) => {
  await page.goto('42')
})
