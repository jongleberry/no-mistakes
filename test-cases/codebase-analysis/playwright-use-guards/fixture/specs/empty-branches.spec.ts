import { test } from '@playwright/test'
import { cartTest } from '../fixtures'

cartTest.use(process.env.CI ? { locale: 'de' } : null)
cartTest.use({ ...(process.env.CI ? { locale: 'fr' } : false) })
test('tools', async ({ page }) => page.goto('tools'))
