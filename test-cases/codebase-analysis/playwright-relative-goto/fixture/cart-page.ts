import type { Browser } from '@playwright/test'

export function cartPage(browser: Browser) {
  return browser.newPage({ baseURL: 'https://example.org/cart/' })
}
