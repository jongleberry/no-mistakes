import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { locale } from '../support'

const shared = { baseURL: 'https://example.org/cart/' }
cartTest.use({ ...shared, ...locale() })
test('tools', async ({ page }) => page.goto('tools'))
