import { test, devices } from '@playwright/test'
import { cartTest } from '../fixtures'
const key = process.env.OPTION
cartTest.use(process.env.CI ? { ...devices['Desktop Chrome'], [key]: 'https://example.org/cart/' } : {})
test('tools', async ({ page }) => page.goto('tools'))
