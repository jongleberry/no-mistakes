import { test as base } from '@playwright/test'

const test = base.extend({ ...JSON.parse(process.env.PW_OPTIONS!) })

test('unknown spread', async ({ page }) => {
  await page.goto('42')
})
