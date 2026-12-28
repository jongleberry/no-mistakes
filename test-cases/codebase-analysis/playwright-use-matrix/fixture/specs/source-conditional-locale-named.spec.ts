import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
namedTest.use(process.env.CI ? { locale: 'de' } : {})

test('tools', async ({ page }) => page.goto('tools'))
