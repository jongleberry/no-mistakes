import { test } from '@playwright/test'
import defaultTest from '../fixtures'
defaultTest.use(process.env.CI ? { baseURL: 'https://example.org/cart/' } : {})

test('tools', async ({ page }) => page.goto('tools'))
