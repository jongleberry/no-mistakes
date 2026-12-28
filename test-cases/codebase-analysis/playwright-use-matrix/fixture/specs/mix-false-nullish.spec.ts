import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { getFalse } from '../support'
cartTest.use(getFalse() ?? { baseURL: 'https://example.org/cart/' })
test('tools', async ({ page }) => page.goto('tools'))
