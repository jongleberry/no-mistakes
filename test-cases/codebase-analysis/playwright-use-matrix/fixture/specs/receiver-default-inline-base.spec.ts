import { test } from '@playwright/test'
import defaultTest from '../fixtures'
defaultTest.use({ baseURL: 'https://example.org/cart/' })

test('tools', async ({ page }) => page.goto('tools'))
