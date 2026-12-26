import { test } from '@playwright/test'

test('link', async ({ page }) => {
  await page.goto('/feed')
  await page.getByRole('link', { name: 'Open photo' }).click()
})

test('router', async ({ page }) => {
  await page.goto('/go')
  await page.getByRole('button', { name: 'Open photo' }).click()
})

test('redirect', async ({ page }) => {
  await page.goto('/old')
})

test('rewrite', async ({ page }) => {
  await page.goto('/alias')
})
