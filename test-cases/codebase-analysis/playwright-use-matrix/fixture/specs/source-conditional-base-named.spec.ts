import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
namedTest.use(process.env.CI ? { baseURL: 'https://example.org/cart/' } : {})

test('tools', async ({ page }) => page.goto('tools'))
