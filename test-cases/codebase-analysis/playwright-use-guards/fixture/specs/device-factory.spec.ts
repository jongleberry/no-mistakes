import { test, devices } from '@playwright/test'
import { cartTest } from '../fixtures'

const getOptions = () => ({ ...devices['Desktop Chrome'], baseURL: 'https://example.org/cart/' })
cartTest.use(getOptions())
test('tools', async ({ page }) => page.goto('tools'))
