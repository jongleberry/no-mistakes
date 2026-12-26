import { test } from '@playwright/test'

test('mapped', async ({ page }) => {
  await page.goto('/old')
  await page.goto('/feed')
  await page.goto('/last')
  await page.goto('/photo/8')
  await page.goto('/maybe')
})
