import { test } from '@playwright/test'
import { cartTest } from '../fixtures'

cartTest.use({ baseURL: 'https://example.org/cart/' })
test('tools', async ({ page }) => page.goto('tools'))
