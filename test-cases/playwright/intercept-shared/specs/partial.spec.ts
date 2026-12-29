import { test } from '@playwright/test'

test('configured feed', async ({ page }) => {
  await page.goto(`/feed/${process.env.SECTION}`)
})
