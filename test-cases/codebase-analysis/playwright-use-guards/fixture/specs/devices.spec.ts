import { test, devices } from '@playwright/test'
import { cartTest } from '../fixtures'

cartTest.use({ ...devices['Desktop Chrome'] })
test('tools', async ({ page }) => page.goto('tools'))
