import { chromium, test as base } from '@playwright/test'

const alias = base
const test = alias.extend({
  browser: async ({}, use) => {
    const browser = await chromium.launch()
    await use(browser)
    await browser.close()
  },
})

test('custom browser fixture', async ({ page }) => {
  await page.goto('42')
})
