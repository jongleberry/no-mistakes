import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
namedTest.use({ ...(process.env.CI ? { locale: 'de' } : undefined) })

test('tools', async ({ page }) => page.goto('tools'))
