import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
const key = process.env.OPTION
cartTest.use({ [key]: 'https://example.org/cart/', baseURL: 'https://example.org/cart/' })
test('tools', async ({ page }) => page.goto('tools'))
