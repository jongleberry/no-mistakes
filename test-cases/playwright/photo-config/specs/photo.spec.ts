import { test } from '@playwright/test'

test('direct', async ({ page }) => {
  await page.goto('/photo/42')
})

test('relative', async ({ page }) => {
  await page.goto('42')
})

test('helper', async ({ page }) => {
  const photo = (id: string) => `/photo/${id}`
  await page.goto(photo('42'))
})
