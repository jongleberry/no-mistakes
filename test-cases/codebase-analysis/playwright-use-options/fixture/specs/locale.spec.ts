import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
namedTest.use({ locale: 'en' })

test('tools', async ({ page }) => page.goto('tools'))
