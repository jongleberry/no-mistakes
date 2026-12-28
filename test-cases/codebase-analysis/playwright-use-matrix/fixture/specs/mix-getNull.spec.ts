import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { getNull } from '../support'
cartTest.use(getNull() || { baseURL: 'https://example.org/cart/' })
test('tools', async ({ page }) => page.goto('tools'))
