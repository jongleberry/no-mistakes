import { test } from '@playwright/test'

const cartTest = test.extend({ baseURL: 'https://example.org/cart/' })
const bag = JSON.parse(process.env.TEST_FIXTURES ?? '{"baseURL":"https://example.org/cart/"}')
const opaque = test.extend(bag)

test('native control', async ({ page }) => {
  await page.goto('tools')
})

cartTest('changed project base', async ({ page }) => {
  await page.goto('42')
})

opaque('unknown extension', async ({ page }) => {
  await page.goto('42')
})
