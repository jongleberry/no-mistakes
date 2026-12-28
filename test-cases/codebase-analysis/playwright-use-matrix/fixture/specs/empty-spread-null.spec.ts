import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
namedTest.use({ ...(process.env.CI ? { locale: 'de' } : null) })

test('tools', async ({ page }) => page.goto('tools'))
