import { test } from '@playwright/test'
import { cartTest } from '../fixtures'

cartTest.use({ ...(process.env.CI ? { locale: 'de' } : undefined) })
test('tools', async ({ page }) => page.goto('tools'))
