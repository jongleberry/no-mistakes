import { test, devices } from '@playwright/test'
import { cartTest } from '../fixtures'
const key = process.env.OPTION
const options = () => ({ ...{ ...devices['Desktop Chrome'], [key]: 'https://example.org/cart/' } })
cartTest.use(options())
test('tools', async ({ page }) => page.goto('tools'))
