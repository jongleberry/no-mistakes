import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
const key = process.env.OPTION
cartTest.use({ baseURL: 'https://example.org/cart/', [key]: 'https://example.org/cart/' })
test('tools', async ({ page }) => page.goto('tools'))
