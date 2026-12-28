import { test } from '@playwright/test'
import { namedTest } from '../fixtures'
namedTest.use({ 'baseURL': 'https://example.org/cart/' })

test('tools', async ({ page }) => page.goto('tools'))
