import type { Page } from '@playwright/test'

export async function openTools(page: Page) {
  await page.goto('tools')
}
