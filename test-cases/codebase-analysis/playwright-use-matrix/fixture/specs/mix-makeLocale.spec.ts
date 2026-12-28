import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { makeLocale } from '../support'
cartTest.use(makeLocale() || { baseURL: 'https://example.org/cart/' })
test('tools', async ({ page }) => page.goto('tools'))
