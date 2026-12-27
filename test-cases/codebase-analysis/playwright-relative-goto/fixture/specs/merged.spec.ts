import { mergeTests, test as photo } from '@playwright/test'
import { test as cart } from '@example/fixtures'

const test = mergeTests(photo, cart)

test('merged', async ({ page }) => {
  await page.goto('42')
})
