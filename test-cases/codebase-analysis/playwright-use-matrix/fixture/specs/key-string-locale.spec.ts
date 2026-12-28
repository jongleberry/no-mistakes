import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
namedTest.use({ 'locale': 'fr' })

test('tools', async ({ page }) => page.goto('tools'))
